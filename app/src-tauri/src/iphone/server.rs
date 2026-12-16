//! The HTTP server an iPhone's shortcut talks to.
//!
//! `GET /v1/ping` and `POST /v1/screenshots`, both with
//! `Authorization: Bearer <token>`. Only peers on the local network
//! (private, link-local, loopback) get an answer: anyone else's connection
//! is closed before a byte is read. No CORS headers, so a web page in a
//! browser on the network can't read the answers.

use std::future::Future;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use http_body_util::{BodyExt, Full, Limited};
use hyper::body::{Bytes, Incoming};
use hyper::header::{AUTHORIZATION, CACHE_CONTROL, CONTENT_LENGTH, CONTENT_TYPE, HeaderValue};
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::{TokioIo, TokioTimer};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::{Semaphore, watch};
use tokio::task::JoinSet;

use super::net::is_allowed_peer;
use super::request::{
    ImageKind, MAX_BODY_BYTES, RateLimiter, Rejection, body_type, device_name, extract_image,
};
use super::token::authorized;
use crate::screenshot::DeliverError;

/// Ports tried after the chosen one is busy (47800, 47801, ... 47819).
pub const PORT_TRIES: u16 = 20;
/// Connections handled at once; more are closed. Each can hold up to
/// 25 MB while it uploads.
pub const MAX_CONNECTIONS: usize = 4;
/// Time allowed for the request headers.
pub const HEADER_TIMEOUT: Duration = Duration::from_secs(10);
/// Time allowed for a whole connection (a 25 MB upload on slow Wi-Fi).
pub const CONNECTION_TIMEOUT: Duration = Duration::from_secs(120);
/// After answering, how long the server keeps reading (and dropping) what the
/// phone still sends, so closing doesn't reset the connection and lose the
/// answer (a refusal is sent before the body is read).
pub const LINGER_TIME: Duration = Duration::from_secs(2);
/// Header that carries the phone's name (Shortcuts' Device Details > Device Name).
pub const DEVICE_HEADER: &str = "x-shothop-device";

/// Takes a received image to the clipboard. Returns the time it took, in
/// milliseconds, from `received_at`.
pub trait Deliver: Send + Sync + 'static {
    fn deliver(
        &self,
        image: Vec<u8>,
        kind: ImageKind,
        device_name: String,
        received_at: Instant,
    ) -> impl Future<Output = Result<u64, DeliverError>> + Send;
}

/// What the ping answer says about this PC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PingInfo {
    pub app: String,
    pub version: String,
    pub pc_name: String,
}

/// What a request did, for the receiver's status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Activity {
    /// A request with the right token (a ping or an upload).
    Contact,
    /// A screenshot reached the clipboard.
    Received { device_name: String },
}

type ActivityListener = Box<dyn Fn(Activity) + Send + Sync>;

/// Everything the request handler needs.
pub struct Handler<D> {
    deliver: D,
    token: RwLock<String>,
    limiter: Mutex<RateLimiter>,
    info: PingInfo,
    on_activity: ActivityListener,
}

impl<D: Deliver> Handler<D> {
    pub fn new(
        deliver: D,
        token: String,
        info: PingInfo,
        on_activity: impl Fn(Activity) + Send + Sync + 'static,
    ) -> Self {
        Self {
            deliver,
            token: RwLock::new(token),
            limiter: Mutex::new(RateLimiter::new()),
            info,
            on_activity: Box::new(on_activity),
        }
    }

    /// Replaces the token; phones with the old one must pair again.
    pub fn set_token(&self, token: String) {
        *self.token.write().unwrap_or_else(|e| e.into_inner()) = token;
    }

    fn is_authorized(&self, header: Option<&str>) -> bool {
        let token = self.token.read().unwrap_or_else(|e| e.into_inner());
        authorized(header, &token)
    }

    /// Answers one request.
    pub async fn handle(&self, req: Request<Incoming>) -> Response<Full<Bytes>> {
        let received_at = Instant::now();
        let route = (req.method().clone(), req.uri().path().to_owned());
        match (&route.0, route.1.as_str()) {
            (&Method::GET, "/v1/ping") => {
                if !self.is_authorized(header(&req, AUTHORIZATION.as_str())) {
                    return pair_again();
                }
                (self.on_activity)(Activity::Contact);
                json_response(
                    StatusCode::OK,
                    &json!({
                        "ok": true,
                        "app": self.info.app,
                        "version": self.info.version,
                        "name": self.info.pc_name,
                    }),
                )
            }
            (&Method::POST, "/v1/screenshots") => self.upload(req, received_at).await,
            (_, "/v1/ping" | "/v1/screenshots") => error_response(&Rejection::new(
                405,
                "method_not_allowed",
                "Use GET /v1/ping or POST /v1/screenshots.",
            )),
            _ => error_response(&Rejection::new(404, "not_found", "Unknown address.")),
        }
    }

    async fn upload(&self, req: Request<Incoming>, received_at: Instant) -> Response<Full<Bytes>> {
        if !self.is_authorized(header(&req, AUTHORIZATION.as_str())) {
            return pair_again();
        }
        (self.on_activity)(Activity::Contact);
        let allowed = self
            .limiter
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .allow(received_at);
        if !allowed {
            return error_response(&Rejection::new(
                429,
                "too_many_requests",
                "Too many screenshots at once. Wait a second and send it again.",
            ));
        }
        let kind = match body_type(header(&req, CONTENT_TYPE.as_str())) {
            Ok(kind) => kind,
            Err(r) => return error_response(&r),
        };
        let declared = header(&req, CONTENT_LENGTH.as_str()).and_then(|v| v.parse::<u64>().ok());
        if declared.is_some_and(|n| n > MAX_BODY_BYTES as u64) {
            return error_response(&Rejection::too_large());
        }
        let name = device_name(header(&req, DEVICE_HEADER));
        let body = match read_body(req.into_body()).await {
            Ok(body) => body,
            Err(r) => return error_response(&r),
        };
        let (kind, image) = match extract_image(&kind, &body) {
            Ok(found) => found,
            Err(r) => {
                log::warn!("refused an iPhone upload: {}", r.code);
                return error_response(&r);
            }
        };
        drop(body);
        match self
            .deliver
            .deliver(image, kind, name.clone(), received_at)
            .await
        {
            Ok(ms) => {
                (self.on_activity)(Activity::Received { device_name: name });
                json_response(StatusCode::OK, &json!({ "ok": true, "ms": ms }))
            }
            Err(DeliverError::Paused) => error_response(&Rejection::new(
                409,
                "paused",
                DeliverError::Paused.to_string(),
            )),
            Err(DeliverError::Stopped) => error_response(&Rejection::new(
                503,
                "closing",
                DeliverError::Stopped.to_string(),
            )),
            Err(DeliverError::Failed(message)) => {
                error_response(&Rejection::new(500, "copy_failed", message))
            }
        }
    }
}

fn header<'a, B>(req: &'a Request<B>, name: &str) -> Option<&'a str> {
    req.headers().get(name).and_then(|v| v.to_str().ok())
}

/// Reads the body, at most [`MAX_BODY_BYTES`].
async fn read_body(body: Incoming) -> Result<Vec<u8>, Rejection> {
    match Limited::new(body, MAX_BODY_BYTES).collect().await {
        Ok(collected) => Ok(collected.to_bytes().to_vec()),
        Err(e) if e.is::<http_body_util::LengthLimitError>() => Err(Rejection::too_large()),
        Err(_) => Err(Rejection::new(
            400,
            "bad_request",
            "The upload stopped before it finished. Send it again.",
        )),
    }
}

fn json_response(status: StatusCode, body: &Value) -> Response<Full<Bytes>> {
    let mut res = Response::new(Full::new(Bytes::from(body.to_string())));
    *res.status_mut() = status;
    let headers = res.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

fn error_response(r: &Rejection) -> Response<Full<Bytes>> {
    let status = StatusCode::from_u16(r.status).unwrap_or(StatusCode::BAD_REQUEST);
    json_response(
        status,
        &json!({ "ok": false, "error": r.code, "message": r.message }),
    )
}

/// 401 with `pair_again`: the shortcut deletes its saved pairing and asks
/// for the pairing code again.
fn pair_again() -> Response<Full<Bytes>> {
    error_response(&Rejection::new(
        401,
        "pair_again",
        "ShotHop doesn't recognise this iPhone. Scan the pairing code in ShotHop again.",
    ))
}

/// Whether a bind error means "try the next port". Windows reports ports
/// reserved by Hyper-V or WSL as access denied.
fn port_busy(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::AddrInUse | io::ErrorKind::PermissionDenied
    )
}

/// The sockets the receiver listens on: IPv4 always, IPv6 when the PC
/// has it (an iPhone may reach `<host>.local` over either).
pub struct Listeners {
    v4: TcpListener,
    v6: Option<TcpListener>,
}

impl Listeners {
    pub fn port(&self) -> io::Result<u16> {
        Ok(self.v4.local_addr()?.port())
    }

    async fn accept(&self) -> io::Result<(tokio::net::TcpStream, SocketAddr)> {
        match &self.v6 {
            Some(v6) => tokio::select! {
                a = self.v4.accept() => a,
                a = v6.accept() => a,
            },
            None => self.v4.accept().await,
        }
    }
}

fn listen(socket: socket2::Socket, addr: SocketAddr) -> io::Result<TcpListener> {
    socket.bind(&addr.into())?;
    socket.listen(16)?;
    let std_listener: std::net::TcpListener = socket.into();
    std_listener.set_nonblocking(true)?;
    TcpListener::from_std(std_listener)
}

/// Listens on `port` on all addresses. Separate IPv4 and IPv6-only
/// sockets, not one dual-stack socket: Windows lets a dual-stack socket
/// share a port another program holds on IPv4, which would send the
/// phone's IPv4 traffic to that program.
fn bind_port(port: u16) -> io::Result<Listeners> {
    let v4_socket = socket2::Socket::new(
        socket2::Domain::IPV4,
        socket2::Type::STREAM,
        Some(socket2::Protocol::TCP),
    )?;
    let v4 = listen(
        v4_socket,
        SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), port),
    )?;
    let port = v4.local_addr()?.port();
    let v6 = socket2::Socket::new(
        socket2::Domain::IPV6,
        socket2::Type::STREAM,
        Some(socket2::Protocol::TCP),
    )
    .and_then(|socket| {
        socket.set_only_v6(true)?;
        listen(
            socket,
            SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), port),
        )
    });
    match v6 {
        Ok(v6) => Ok(Listeners { v4, v6: Some(v6) }),
        // Someone else has the port on IPv6: try the next one.
        Err(e) if port_busy(&e) => Err(e),
        // No IPv6 on this PC.
        Err(_) => Ok(Listeners { v4, v6: None }),
    }
}

/// Binds `preferred`, or the next free port of the [`PORT_TRIES`] after it.
/// Port 0 lets Windows choose (tests).
pub fn bind(preferred: u16) -> io::Result<(Listeners, u16)> {
    let mut last = None;
    let tries = if preferred == 0 { 3 } else { PORT_TRIES };
    for offset in 0..tries {
        // Port 0: a new random port each try.
        let port = if preferred == 0 {
            0
        } else {
            match preferred.checked_add(offset) {
                Some(port) => port,
                None => break,
            }
        };
        match bind_port(port) {
            Ok(listeners) => {
                let actual = listeners.port()?;
                return Ok((listeners, actual));
            }
            Err(e) if port_busy(&e) => last = Some(e),
            Err(e) => return Err(e),
        }
    }
    Err(last.unwrap_or_else(|| io::Error::from(io::ErrorKind::AddrInUse)))
}

/// Answers connections on `listener` until `shutdown` turns true. Then the
/// listener is closed and every open connection is dropped, so nothing is
/// left listening.
pub async fn serve<D: Deliver>(
    listener: Listeners,
    handler: Arc<Handler<D>>,
    mut shutdown: watch::Receiver<bool>,
) {
    let slots = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            changed = shutdown.changed() => {
                if changed.is_err() || *shutdown.borrow() {
                    break;
                }
            }
            accepted = listener.accept() => {
                let (stream, peer) = match accepted {
                    Ok(a) => a,
                    Err(e) => {
                        log::warn!("the iPhone receiver couldn't accept a connection: {}", e.kind());
                        tokio::time::sleep(Duration::from_millis(100)).await;
                        continue;
                    }
                };
                if !is_allowed_peer(peer.ip()) {
                    // Not from the local network: say nothing.
                    log::warn!("the iPhone receiver refused a connection from outside the local network");
                    continue;
                }
                let Ok(slot) = slots.clone().try_acquire_owned() else {
                    log::warn!("the iPhone receiver is busy; a connection was closed");
                    continue;
                };
                while connections.try_join_next().is_some() {}
                let handler = handler.clone();
                connections.spawn(async move {
                    let _slot = slot;
                    let service = hyper::service::service_fn(move |req| {
                        let handler = handler.clone();
                        async move { Ok::<_, std::convert::Infallible>(handler.handle(req).await) }
                    });
                    let conn = hyper::server::conn::http1::Builder::new()
                        .timer(TokioTimer::new())
                        .header_read_timeout(HEADER_TIMEOUT)
                        .keep_alive(false)
                        .serve_connection(TokioIo::new(stream), service)
                        .without_shutdown();
                    match tokio::time::timeout(CONNECTION_TIMEOUT, conn).await {
                        Ok(Ok(parts)) => linger_close(parts.io.into_inner()).await,
                        Ok(Err(_)) => {}
                        Err(_) => log::warn!("an iPhone upload took too long and was stopped"),
                    }
                });
            }
        }
    }
    drop(listener);
    connections.abort_all();
    while connections.join_next().await.is_some() {}
}

/// Closes a connection without losing the answer: sends FIN, then reads and
/// drops what the peer still sends (at most [`MAX_BODY_BYTES`], for at most
/// [`LINGER_TIME`]). Closing a socket with unread data makes Windows (and
/// Linux) send a reset, and a reset can wipe the answer from the phone's
/// buffer before the shortcut reads it. Nothing read here is kept.
async fn linger_close(mut stream: tokio::net::TcpStream) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    if stream.shutdown().await.is_err() {
        return;
    }
    let drain = async {
        let mut buf = [0u8; 8192];
        let mut left = MAX_BODY_BYTES;
        while left > 0 {
            match stream.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => left = left.saturating_sub(n),
            }
        }
    };
    let _ = tokio::time::timeout(LINGER_TIME, drain).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busy_port_moves_to_the_next_free_one() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            // Take a port on every address, as another program would.
            let (taken, port) = bind(0).unwrap();
            let (_ours, actual) = bind(port).unwrap();
            assert_ne!(actual, port);
            assert!(actual > port && actual < port + PORT_TRIES);
            drop(taken);
        });
    }

    #[test]
    fn a_busy_ipv4_only_port_also_moves_on() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let other = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
            let port = other.local_addr().unwrap().port();
            let (_ours, actual) = bind(port).unwrap();
            assert_ne!(actual, port);
        });
    }

    #[test]
    fn a_busy_ipv6_port_also_moves_on() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let Ok(other) = std::net::TcpListener::bind("[::]:0") else {
                return; // No IPv6 on this PC.
            };
            let port = other.local_addr().unwrap().port();
            if std::net::TcpListener::bind(("0.0.0.0", port)).is_err() {
                return; // The other socket is dual-stack: covered above.
            }
            let (_ours, actual) = bind(port).unwrap();
            assert_ne!(actual, port);
        });
    }

    #[test]
    fn error_bodies_are_json_with_a_code_and_message() {
        let res = pair_again();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(res.headers()[CONTENT_TYPE], "application/json");
        assert!(res.headers().get("access-control-allow-origin").is_none());
    }
}
