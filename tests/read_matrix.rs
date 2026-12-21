#![cfg(feature = "io")]

use rhai::{packages::Package, Array, Engine, EvalAltResult, FLOAT};
use rhai_sci::SciPackage;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

fn read_http_csv(status: &'static str, body: &'static str) -> Result<Array, Box<EvalAltResult>> {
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

        write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
    });

    let mut engine = Engine::new();
    engine.register_global_module(SciPackage::new().as_shared_module());
    let result = engine.eval::<Array>(&format!(r#"read_matrix("http://{address}/matrix.csv")"#));
    server.join().unwrap();
    result
}

fn read_remote_matrix(body: &'static str) -> Vec<Vec<FLOAT>> {
    read_http_csv("200 OK", body)
        .unwrap()
        .into_iter()
        .map(|row| {
            row.cast::<Array>()
                .into_iter()
                .map(|cell| cell.cast::<FLOAT>())
                .collect()
        })
        .collect()
}

#[test]
fn read_matrix_rejects_http_errors_with_a_valid_csv_body() {
    let error = read_http_csv("404 Not Found", include_str!("fixtures/sample_matrix.csv"))
        .expect_err("an HTTP error must never be parsed as CSV");
    assert!(error.to_string().contains("HTTP 404"), "{error}");
}

#[test]
fn read_matrix_reads_quoted_headers_booleans_and_blank_fields() {
    let result = read_remote_matrix(concat!(
        "\"first, name\",2024,enabled\r\n",
        "\"1.5\",2e-2,TRUE\r\n",
        ",2,False\r\n",
        "5,\"\",FALSE\r\n",
        "3,-4.25,false"
    ));
    assert_eq!(result, vec![vec![1.5, 0.02, 1.0], vec![3.0, -4.25, 0.0]]);
}

#[test]
fn read_matrix_keeps_numeric_first_records() {
    assert_eq!(
        read_remote_matrix("2024,2025\n1,2\n3,4\n"),
        vec![vec![2024.0, 2025.0], vec![1.0, 2.0], vec![3.0, 4.0]]
    );
    assert_eq!(read_remote_matrix(" 1.5 \n\n2"), vec![vec![1.5], vec![2.0]]);
}

#[test]
fn read_matrix_accepts_empty_and_missing_only_data() {
    for body in ["", "x,y\n", "x,y\n,\n\"\",\"   \"\n"] {
        assert!(read_remote_matrix(body).is_empty());
    }
}

#[test]
fn read_matrix_reports_uneven_rows_and_nonnumeric_data() {
    for body in ["x,y\n1,2\n3\n", "x,y\n1,2\n3,4,5\n"] {
        let error = read_http_csv("200 OK", body).unwrap_err().to_string();
        assert!(
            error.contains("line: 3") && error.contains("fields"),
            "{error}"
        );
    }
    let error = read_http_csv("200 OK", "x,y\n1,2\n3,oops\n")
        .unwrap_err()
        .to_string();
    assert!(error.contains("line 3, column 2"), "{error}");
}
