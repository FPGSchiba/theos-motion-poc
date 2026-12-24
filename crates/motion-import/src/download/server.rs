//! A small HTTP server on this machine for the tests: it counts requests and never hangs.

use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// The longest the server waits for a client.
const PATIENCE: Duration = Duration::from_secs(5);

/// What the server says to a request for one path.
#[derive(Clone)]
pub(crate) struct Reply {
    status: &'static str,
    /// More header lines, each ending in CRLF.
    headers: String,
    body: Vec<u8>,
}

impl Reply {
    pub(crate) fn ok(body: &[u8]) -> Self {
        Self {
            status: "200 OK",
            headers: String::new(),
            body: body.to_vec(),
        }
    }

    pub(crate) fn status(status: &'static str) -> Self {
        Self {
            status,
            ..Self::ok(b"no")
        }
    }

    pub(crate) fn redirect(to: &str) -> Self {
        Self {
            headers: format!("Location: {to}\r\n"),
            ..Self::status("302 Found")
        }
    }
}

/// A running server; it stops when it is dropped.
pub(crate) struct Server {
    address: SocketAddr,
    requests: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Server {
    /// Starts a server that knows `routes` (`("/a.zip", reply)`) and says 404 to the rest.
    pub(crate) fn start(routes: &[(&str, Reply)]) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let address = listener.local_addr().expect("an address");
        let requests = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let routes: Vec<(String, Reply)> = routes
            .iter()
            .map(|(path, reply)| ((*path).to_owned(), reply.clone()))
            .collect();
        let (count, stopped) = (Arc::clone(&requests), Arc::clone(&stop));
        let worker = thread::spawn(move || {
            for stream in listener.incoming() {
                if stopped.load(Ordering::SeqCst) {
                    break;
                }
                // A client that goes away in the middle is no fault of the server.
                let _ = stream.and_then(|stream| answer(stream, &routes, &count));
            }
        });
        Self {
            address,
            requests,
            stop,
            worker: Some(worker),
        }
    }

    /// The address of `path` on this server.
    pub(crate) fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
    }

    /// How many requests came so far; a connection counts even when it sends no HTTP.
    pub(crate) fn requests(&self) -> usize {
        self.requests.load(Ordering::SeqCst)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wakes the worker, which waits for a connection.
        let woken = TcpStream::connect_timeout(&self.address, PATIENCE).is_ok();
        if let Some(worker) = self.worker.take()
            && woken
        {
            let _ = worker.join();
        }
    }
}

fn answer(
    mut stream: TcpStream,
    routes: &[(String, Reply)],
    requests: &AtomicUsize,
) -> std::io::Result<()> {
    requests.fetch_add(1, Ordering::SeqCst);
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let mut request = Vec::new();
    let mut buffer = [0_u8; 1024];
    while !request.ends_with(b"\r\n\r\n") {
        let read = stream.read(&mut buffer)?;
        request.extend_from_slice(&buffer[..read]);
        // A method starts with a letter; a request that does not (a TLS hello, say) is not HTTP.
        let is_http = request.first().is_some_and(u8::is_ascii_alphabetic);
        if read == 0 || !is_http {
            return Ok(());
        }
    }
    let text = String::from_utf8_lossy(&request);
    let path = text.split_whitespace().nth(1).unwrap_or_default();
    let missing = Reply::status("404 Not Found");
    let reply = routes
        .iter()
        .find(|(route, _)| route == path)
        .map_or(&missing, |(_, reply)| reply);
    write!(
        stream,
        "HTTP/1.1 {}\r\n{}Content-Length: {}\r\nConnection: close\r\n\r\n",
        reply.status,
        reply.headers,
        reply.body.len()
    )?;
    stream.write_all(&reply.body)?;
    stream.flush()
}
