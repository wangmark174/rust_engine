use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

#[derive(Debug, Deserialize)]
struct AnalyticsInput {
    total_sales: f64,
    total_expenses: f64,
}

#[derive(Debug, Serialize)]
struct AnalyticsResult {
    total_sales: f64,
    total_expenses: f64,
    total_profit: f64,
    profit_margin: f64,
}

fn calculate_analytics(data: AnalyticsInput) -> AnalyticsResult {
    let profit = data.total_sales - data.total_expenses;

    let profit_margin = if data.total_sales > 0.0 {
        (profit / data.total_sales) * 100.0
    } else {
        0.0
    };

    AnalyticsResult {
        total_sales: data.total_sales,
        total_expenses: data.total_expenses,
        total_profit: profit,
        profit_margin,
    }
}

fn send_response(
    stream: &mut TcpStream,
    status: &str,
    body: &str,
) {
    let response = format!(
        "HTTP/1.1 {}\r\n\
         Content-Type: application/json\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
         Access-Control-Allow-Headers: Content-Type\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\
         \r\n\
         {}",
        status,
        body.len(),
        body
    );

    let _ = stream.write_all(response.as_bytes());
}

fn handle_request(mut stream: TcpStream) {
    let mut buffer = [0u8; 16384];

    let bytes_read = match stream.read(&mut buffer) {
        Ok(size) => size,
        Err(_) => return,
    };

    if bytes_read == 0 {
        return;
    }

    let request = String::from_utf8_lossy(&buffer[..bytes_read]);

    let mut lines = request.lines();

    let request_line = match lines.next() {
        Some(line) => line,
        None => return,
    };

    let parts: Vec<&str> = request_line.split_whitespace().collect();

    if parts.len() < 2 {
        send_response(
            &mut stream,
            "400 Bad Request",
            r#"{"error":"Invalid HTTP request"}"#,
        );
        return;
    }

    let method = parts[0];
    let path = parts[1];

    // ------------------------------------------
    // CORS preflight
    // ------------------------------------------

    if method == "OPTIONS" {
        send_response(
            &mut stream,
            "204 No Content",
            "",
        );
        return;
    }

    // ------------------------------------------
    // Health check
    // ------------------------------------------

    if method == "GET" && path == "/health" {
        send_response(
            &mut stream,
            "200 OK",
            r#"{"status":"ok","engine":"rust","message":"Rust analytics engine is running"}"#,
        );
        return;
    }

    // ------------------------------------------
    // Analytics endpoint
    // ------------------------------------------

    if method == "POST" && path == "/analytics" {
        let body = match request.find("\r\n\r\n") {
            Some(position) => &request[position + 4..],
            None => {
                send_response(
                    &mut stream,
                    "400 Bad Request",
                    r#"{"error":"Missing request body"}"#,
                );
                return;
            }
        };

        let input: AnalyticsInput = match serde_json::from_str(body.trim()) {
            Ok(data) => data,
            Err(_) => {
                send_response(
                    &mut stream,
                    "400 Bad Request",
                    r#"{"error":"Invalid JSON"}"#,
                );
                return;
            }
        };

        let result = calculate_analytics(input);

        let json = match serde_json::to_string(&result) {
            Ok(value) => value,
            Err(_) => {
                send_response(
                    &mut stream,
                    "500 Internal Server Error",
                    r#"{"error":"Failed to create response"}"#,
                );
                return;
            }
        };

        send_response(
            &mut stream,
            "200 OK",
            &json,
        );

        return;
    }

    // ------------------------------------------
    // Unknown route
    // ------------------------------------------

    send_response(
        &mut stream,
        "404 Not Found",
        r#"{"error":"Route not found"}"#,
    );
}

fn main() {
    let port = std::env::var("PORT")
        .unwrap_or_else(|_| "7878".to_string());

    let address = format!("0.0.0.0:{}", port);

    let listener = match TcpListener::bind(&address) {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("Failed to start Rust server: {}", error);
            return;
        }
    };

    println!("======================================");
    println!(" BizAnalytics Rust Analytics Engine");
    println!("======================================");
    println!("Rust server running at:");
    println!("http://{}", address);
    println!();
    println!("Available endpoints:");
    println!("GET  /health");
    println!("POST /analytics");
    println!();
    println!("Press Ctrl+C to stop.");
    println!("======================================");

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                handle_request(stream);
            }

            Err(error) => {
                eprintln!("Connection error: {}", error);
            }
        }
    }
}