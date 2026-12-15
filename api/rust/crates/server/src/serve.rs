//! Binds the listener and serves the router. Owns the accept loop, so it can bound the header read and drain on shutdown.

use std::io;
use std::time::Duration;

use axum::Router;
use hyper::server::conn::http1;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::server::graceful::GracefulShutdown;
use hyper_util::service::TowerToHyperService;
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::task::{JoinHandle, JoinSet};

/// A client that takes longer than this to send its headers is dropped.
const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(5);

pub struct ServeOptions {
    pub host: String,
    pub port: u16,
    /// After this long, connections still open are cut so shutdown cannot hang.
    pub shutdown_timeout: Duration,
}

pub struct RunningServer {
    /// `http://host:port`, with IPv6 literals bracketed.
    pub url: String,
    stop: oneshot::Sender<()>,
    task: JoinHandle<()>,
}

impl RunningServer {
    /// Stops accepting connections, lets in-flight requests finish up to the shutdown timeout, then returns.
    pub async fn shutdown(self) {
        // The accept loop is gone if the send fails: it only ends after a stop or when this handle is dropped.
        let _ = self.stop.send(());
        if let Err(error) = self.task.await {
            tracing::error!(%error, "server task failed");
        }
    }
}

/// # Errors
/// Returns the bind error when the address is taken or unavailable.
pub async fn serve(app: Router, options: ServeOptions) -> io::Result<RunningServer> {
    let listener = TcpListener::bind((options.host.as_str(), options.port)).await?;
    // `SocketAddr` displays IPv6 addresses bracketed, so the URL is valid for both families.
    let url = format!("http://{}", listener.local_addr()?);
    let (stop, stopped) = oneshot::channel();
    let task = tokio::spawn(accept_until_stopped(listener, app, options.shutdown_timeout, stopped));
    Ok(RunningServer { url, stop, task })
}

async fn accept_until_stopped(
    listener: TcpListener,
    app: Router,
    shutdown_timeout: Duration,
    mut stopped: oneshot::Receiver<()>,
) {
    let mut builder = http1::Builder::new();
    builder
        .timer(TokioTimer::new())
        .header_read_timeout(HEADER_READ_TIMEOUT);
    let graceful = GracefulShutdown::new();
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            _ = &mut stopped => break,
            accepted = listener.accept() => match accepted {
                Ok((stream, _peer)) => {
                    let connection = builder.serve_connection(TokioIo::new(stream), TowerToHyperService::new(app.clone()));
                    let connection = graceful.watch(connection);
                    connections.spawn(async move {
                        if let Err(error) = connection.await {
                            tracing::debug!(%error, "connection closed with an error");
                        }
                    });
                }
                Err(error) => tracing::warn!(%error, "accept failed"),
            },
            Some(_) = connections.join_next(), if !connections.is_empty() => {}
        }
    }
    drop(listener);
    if tokio::time::timeout(shutdown_timeout, graceful.shutdown())
        .await
        .is_err()
    {
        connections.abort_all();
    }
    while connections.join_next().await.is_some() {}
}
