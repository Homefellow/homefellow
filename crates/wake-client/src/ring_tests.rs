//! The POST `ring` makes, against small servers on 127.0.0.1 (which `ring` itself refuses to ring: these call
//! the POST under its checks): one empty POST, and whatever the other end does, it comes back without failing,
//! within its timeout, having read little.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use crate::client::{post_empty, test_agent};
use crate::{ring, Rang, RING_RESPONSE_LIMIT, RING_TIMEOUT};

fn ring_here(address: &str) -> Rang {
    post_empty(test_agent(), address)
}

/// What one request looked like.
struct Seen {
    request_line: String,
    headers: Vec<String>,
    body: Vec<u8>,
}

/// A server answering one request with `status`, telling the test what it saw.
fn one_answer(status: u16) -> (String, mpsc::Receiver<Seen>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut request_line = String::new();
        reader.read_line(&mut request_line).unwrap();
        let mut headers = Vec::new();
        let mut length = 0usize;
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let line = line.trim_end().to_owned();
            if line.is_empty() {
                break;
            }
            if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                length = v.trim().parse().unwrap();
            }
            headers.push(line);
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        let mut stream: TcpStream = stream;
        write!(
            stream,
            "HTTP/1.1 {status} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        tx.send(Seen {
            request_line: request_line.trim_end().to_owned(),
            headers,
            body,
        })
        .unwrap();
    });
    (format!("http://127.0.0.1:{port}/w/00ab"), rx)
}

#[test]
fn a_ring_is_one_empty_post() {
    let (address, seen) = one_answer(204);
    assert_eq!(ring_here(&address), Rang::Taken);
    let seen = seen.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(seen.request_line, "POST /w/00ab HTTP/1.1");
    assert!(seen.body.is_empty());
    assert!(!seen
        .headers
        .iter()
        .any(|h| h.to_ascii_lowercase().starts_with("authorization")));
}

#[test]
fn any_answer_but_2xx_is_not_taken_and_never_an_error() {
    for status in [404, 429, 500] {
        let (address, _seen) = one_answer(status);
        assert_eq!(ring_here(&address), Rang::NotTaken, "{status}");
    }
}

#[test]
fn a_redirect_is_not_followed() {
    let (address, seen) = one_answer(307);
    assert_eq!(ring_here(&address), Rang::NotTaken);
    assert!(seen.recv_timeout(Duration::from_secs(5)).is_ok());
}

#[test]
fn nothing_listening_or_not_an_address_is_not_taken() {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    assert_eq!(
        ring_here(&format!("http://127.0.0.1:{port}/w/00ab")),
        Rang::NotTaken
    );
    assert_eq!(ring_here("not an address"), Rang::NotTaken);
}

#[test]
fn a_relay_that_never_answers_is_given_up_on_in_time() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    // Accepts, then says nothing until the test is over.
    thread::spawn(move || {
        let held = listener.accept();
        thread::sleep(RING_TIMEOUT * 3);
        drop(held);
    });
    let started = Instant::now();
    assert_eq!(
        ring_here(&format!("http://127.0.0.1:{port}/w/00ab")),
        Rang::NotTaken
    );
    assert!(
        started.elapsed() < RING_TIMEOUT + Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn ring_never_reaches_a_local_server_even_if_listed() {
    let (address, seen) = one_answer(204);
    let origin = address.trim_end_matches("/w/00ab").to_owned();
    assert_eq!(ring(&address, &[origin.as_str()]), Rang::NotTaken);
    assert_eq!(
        ring(
            &address.replace("http://", "https://"),
            &[origin.replace("http://", "https://").as_str()]
        ),
        Rang::NotTaken
    );
    assert!(
        seen.recv_timeout(Duration::from_millis(300)).is_err(),
        "nothing was sent"
    );
}

#[test]
fn a_huge_answer_is_not_read() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 4096];
        let _ = stream.read(&mut buf);
        let _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: 104857600\r\n\r\n"
        );
        let chunk = vec![b'x'; 64 * 1024];
        let mut sent = 0usize;
        while sent < 100 * 1024 * 1024 {
            if stream.write_all(&chunk).is_err() {
                break;
            }
            sent += chunk.len();
        }
        let _ = tx.send(sent);
    });
    let started = Instant::now();
    assert_eq!(
        ring_here(&format!("http://127.0.0.1:{port}/w/00ab")),
        Rang::Taken
    );
    assert!(started.elapsed() < RING_TIMEOUT);
    // The client stopped reading after its limit and hung up: the server couldn't send it all.
    let sent = rx.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(sent < 100 * 1024 * 1024, "{sent}");
    let _ = RING_RESPONSE_LIMIT;
}
