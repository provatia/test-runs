//! The rest of a request's body once the request is answered.

use std::future::poll_fn;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll};
use std::time::Duration;

use axum::body::{Body, Bytes, HttpBody};
use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;
use hyper::body::{Frame, SizeHint};
use tokio::time::timeout;

/// How long the rest of a body is read, and how long while none of it
/// arrives: nginx's defaults for the same (nginx documentation,
/// "`ngx_http_core_module`", `lingering_time` and `lingering_timeout`).
const LONGEST: Duration = Duration::from_secs(30);
const LONGEST_PAUSE: Duration = Duration::from_secs(5);

/// Answers as `next` does, and then reads and drops what is left unread of
/// the request's body, until it ends, for at most 30 s, and at most 5 s
/// without a byte. The connection serves another request once the body has
/// ended, and is closed otherwise.
///
/// TCP resets a connection closed with bytes unread, which can take the
/// answer from a client that still sends (RFC 9112, section 9.6): a page
/// that sends 30 MB learns in Firefox of a failed network alone, and waits
/// on in Safari.
pub(crate) async fn read_out(request: Request, next: Next) -> Response {
    let mut unread = None;
    let request = request.map(|body| {
        if body.is_end_stream() {
            return body;
        }
        let body = Shared(Arc::new(Mutex::new(body)));
        unread = Some(body.clone());
        Body::new(body)
    });
    let answer = next.run(request).await;
    // Not before the answer: the first read of its body asks a client for it
    // that waits for `100 Continue`.
    if let Some(body) = unread {
        tokio::spawn(discard(body));
    }
    answer
}

async fn discard(mut body: Shared) {
    let reading = async {
        let mut chunk = async || poll_fn(|context| Pin::new(&mut body).poll_frame(context)).await;
        while let Ok(Some(Ok(_))) = timeout(LONGEST_PAUSE, chunk()).await {}
    };
    // The client has its answer, whether or not the body ends in time.
    let _ = timeout(LONGEST, reading).await;
}

/// A body that can still be read once the handler of its request has dropped
/// it.
#[derive(Clone)]
struct Shared(Arc<Mutex<Body>>);

impl Shared {
    fn body(&self) -> MutexGuard<'_, Body> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl HttpBody for Shared {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
        Pin::new(&mut *self.body()).poll_frame(context)
    }

    /// The length the request declares, by which a handler refuses a body
    /// before it reads any, and keeps room for no more than it holds.
    fn size_hint(&self) -> SizeHint {
        self.body().size_hint()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use axum::routing::post;
    use axum::{Router, middleware};
    use hyper::server::conn::http1;
    use hyper_util::rt::TokioIo;
    use hyper_util::service::TowerToHyperService;
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _, DuplexStream, duplex};
    use tokio::time::Instant;
    use tower::ServiceExt as _;

    use crate::app;
    use crate::process::tests::Stand;

    const LENGTH: usize = 30_000_000;

    /// The client's end of a connection to what a process serves, once it has
    /// sent `sent` of the body of a request with the header line `more`, which
    /// is refused without its body, and has the whole answer.
    async fn refused(more: &str, sent: &[u8]) -> DuplexStream {
        let (mut client, server) = duplex(1024 * 1024);
        let app =
            TowerToHyperService::new(app(&Stand::on("postgres://nobody@localhost/none", true)));
        tokio::spawn(http1::Builder::new().serve_connection(TokioIo::new(server), app));
        let head =
            format!("POST /work HTTP/1.1\r\nHost: a\r\nContent-Length: {LENGTH}\r\n{more}\r\n");
        let begun = [head.as_bytes(), sent].concat();
        client.write_all(&begun).await.expect("the head is sent");
        let answer = head_of_answer(&mut client).await;
        assert!(answer.starts_with("HTTP/1.1 405"), "{answer}");
        assert!(answer.contains("content-length: 0\r\n"), "{answer}");
        client
    }

    async fn head_of_answer(client: &mut DuplexStream) -> String {
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            head.push(client.read_u8().await.expect("an answer"));
        }
        String::from_utf8(head).expect("a head of text")
    }

    #[tokio::test]
    async fn a_handler_knows_the_length_a_body_declares_before_it_reads_any() {
        let declared = async |request: Request| format!("{:?}", request.body().size_hint().exact());
        let app = Router::new()
            .route("/", post(declared))
            .layer(middleware::from_fn(read_out));
        let request = Request::post("/").body(Body::from("four"));
        let answer = app.oneshot(request.expect("a request")).await;
        let known = axum::body::to_bytes(answer.expect("an answer").into_body(), 100).await;
        assert_eq!(known.expect("its text"), "Some(4)");
    }

    /// services/api-conventions#Long upload refused at once
    #[tokio::test(start_paused = true)]
    async fn an_upload_refused_at_once_is_told_why_and_its_connection_serves_on() {
        let mut client = refused("", &[0; 1024]).await;
        let rest = vec![0; LENGTH - 1024];
        client.write_all(&rest).await.expect("the rest is read");
        let next = b"GET /work HTTP/1.1\r\nHost: a\r\n\r\n";
        client.write_all(next).await.expect("the next is sent");
        let answer = head_of_answer(&mut client).await;
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    }

    /// services/api-conventions#Refused body without an end
    /// services/api-conventions#Refused body that stops arriving
    /// services/api-conventions#Refusal in place of 100 Continue
    #[tokio::test(start_paused = true)]
    async fn a_connection_whose_refused_body_does_not_end_is_closed() {
        for (more, sent, drips, closed_after) in [
            ("", 1, true, 30),
            ("", 1, false, 5),
            ("Expect: 100-continue\r\n", 0, false, 5),
        ] {
            let mut client = refused(more, &vec![0; sent]).await;
            let answered = Instant::now();
            let mut end = [0; 1];
            while drips
                && timeout(Duration::from_secs(1), client.read(&mut end))
                    .await
                    .is_err()
            {
                // Fails once the connection is closed, which is read next.
                let _ = client.write_all(&[0]).await;
            }
            assert_eq!(client.read(&mut end).await.expect("its end"), 0);
            assert_eq!(answered.elapsed().as_secs(), closed_after);
        }
    }
}
