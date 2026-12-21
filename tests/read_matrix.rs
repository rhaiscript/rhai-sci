#![cfg(feature = "io")]

use rhai::{packages::Package, Array, Engine};
use rhai_sci::SciPackage;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

#[test]
fn read_matrix_rejects_http_errors_with_a_valid_csv_body() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        for line in BufReader::new(&mut stream).lines() {
            if line.unwrap().is_empty() {
                break;
            }
        }

        let body = include_str!("fixtures/sample_matrix.csv");
        write!(
            stream,
            "HTTP/1.1 404 Not Found\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
    });

    let mut engine = Engine::new();
    engine.register_global_module(SciPackage::new().as_shared_module());
    let error = engine
        .eval::<Array>(&format!(r#"read_matrix("http://{address}/missing.csv")"#))
        .expect_err("an HTTP error must never be parsed as CSV");
    server.join().unwrap();
    assert!(error.to_string().contains("HTTP 404"), "{error}");
}
