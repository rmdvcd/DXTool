use crate::analyzer;
use crate::cli::{Selection, ServeOptions};
use crate::jobs;
use crate::model::json_string;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::thread;
use std::time::Duration;

const MAX_HEADER_SIZE: usize = 64 * 1024;
const MAX_BODY_SIZE: usize = 64 * 1024;

pub fn run(options: ServeOptions) -> Result<(), String> {
    let listener = TcpListener::bind((options.host.as_str(), options.port))
        .map_err(|error| format!("cannot bind GUI server: {error}"))?;
    let address = listener
        .local_addr()
        .map_err(|error| format!("cannot determine GUI address: {error}"))?;
    println!("dxdiag GUI listening on http://{address}");
    println!("Press Ctrl+C to stop. The GUI uses only same-origin API requests.");

    for incoming in listener.incoming() {
        match incoming {
            Ok(stream) => {
                thread::spawn(move || {
                    if let Err(error) = handle_connection(stream) {
                        eprintln!("dxdiag connection error: {error}");
                    }
                });
            }
            Err(error) => eprintln!("dxdiag accept error: {error}"),
        }
    }
    Ok(())
}

struct Request {
    method: String,
    path: String,
    query: Vec<(String, String)>,
}

struct Response {
    status: u16,
    content_type: &'static str,
    body: Vec<u8>,
}

impl Response {
    fn new(status: u16, content_type: &'static str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            content_type,
            body: body.into(),
        }
    }

    fn json(status: u16, body: String) -> Self {
        Self::new(status, "application/json; charset=utf-8", body.into_bytes())
    }

    fn error(status: u16, message: impl AsRef<str>) -> Self {
        Self::json(
            status,
            format!("{{\"error\":{}}}", json_string(message.as_ref())),
        )
    }
}

fn handle_connection(mut stream: TcpStream) -> Result<(), String> {
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .map_err(|error| error.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_secs(15)))
        .map_err(|error| error.to_string())?;
    let response = match read_request(&mut stream) {
        Ok(request) => route(&request),
        Err(error) => Response::error(400, error),
    };
    write_response(&mut stream, response)
}

fn read_request(stream: &mut TcpStream) -> Result<Request, String> {
    let mut data = Vec::new();
    let mut chunk = [0_u8; 4096];
    let header_end = loop {
        if let Some(position) = find_bytes(&data, b"\r\n\r\n") {
            if position + 4 > MAX_HEADER_SIZE {
                return Err("request headers are too large".to_string());
            }
            break position + 4;
        }
        if data.len() > MAX_HEADER_SIZE {
            return Err("request headers are too large".to_string());
        }
        let count = stream
            .read(&mut chunk)
            .map_err(|error| format!("cannot read request: {error}"))?;
        if count == 0 {
            return Err("empty request".to_string());
        }
        data.extend_from_slice(&chunk[..count]);
    };

    let headers = String::from_utf8_lossy(&data[..header_end]).into_owned();
    let mut lines = headers.split("\r\n");
    let request_line = lines
        .next()
        .ok_or_else(|| "missing request line".to_string())?;
    let mut parts = request_line.split_whitespace();
    let method = parts
        .next()
        .ok_or_else(|| "missing HTTP method".to_string())?;
    let target = parts
        .next()
        .ok_or_else(|| "missing request target".to_string())?;
    let version = parts
        .next()
        .ok_or_else(|| "missing HTTP version".to_string())?;
    if version != "HTTP/1.1" && version != "HTTP/1.0" {
        return Err("unsupported HTTP version".to_string());
    }

    let mut content_length = 0_usize;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                content_length = value
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| "invalid Content-Length".to_string())?;
            }
        }
    }
    if content_length > MAX_BODY_SIZE {
        return Err("request body is too large".to_string());
    }
    while data.len() < header_end + content_length {
        let count = stream
            .read(&mut chunk)
            .map_err(|error| format!("cannot read request body: {error}"))?;
        if count == 0 {
            return Err("incomplete request body".to_string());
        }
        data.extend_from_slice(&chunk[..count]);
    }

    let (path, query) = parse_target(target)?;
    Ok(Request {
        method: method.to_string(),
        path,
        query,
    })
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn parse_target(target: &str) -> Result<(String, Vec<(String, String)>), String> {
    let (raw_path, raw_query) = target.split_once('?').unwrap_or((target, ""));
    if !raw_path.starts_with('/') {
        return Err("request target must be an absolute path".to_string());
    }
    let path = url_decode(raw_path)?;
    let mut query = Vec::new();
    if !raw_query.is_empty() {
        for item in raw_query.split('&') {
            if item.is_empty() {
                continue;
            }
            let (key, value) = item.split_once('=').unwrap_or((item, ""));
            query.push((url_decode(key)?, url_decode(value)?));
        }
    }
    Ok((path, query))
}

fn url_decode(value: &str) -> Result<String, String> {
    let bytes = value.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                output.push(b' ');
                index += 1;
            }
            b'%' => {
                if index + 2 >= bytes.len() {
                    return Err("incomplete percent escape".to_string());
                }
                let high = hex_value(bytes[index + 1])
                    .ok_or_else(|| "invalid percent escape".to_string())?;
                let low = hex_value(bytes[index + 2])
                    .ok_or_else(|| "invalid percent escape".to_string())?;
                output.push((high << 4) | low);
                index += 3;
            }
            byte => {
                output.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8(output).map_err(|_| "request contains invalid UTF-8".to_string())
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn query_value<'a>(query: &'a [(String, String)], name: &str) -> Option<&'a str> {
    query
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

fn route(request: &Request) -> Response {
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/") | ("GET", "/index.html") => Response::new(
            200,
            "text/html; charset=utf-8",
            include_str!("gui/index.html").as_bytes().to_vec(),
        ),
        ("GET", "/app.js") => Response::new(
            200,
            "text/javascript; charset=utf-8",
            include_str!("gui/app.js").as_bytes().to_vec(),
        ),
        ("GET", "/styles.css") => Response::new(
            200,
            "text/css; charset=utf-8",
            include_str!("gui/styles.css").as_bytes().to_vec(),
        ),
        ("GET", "/api/health") => Response::json(
            200,
            "{\"status\":\"ok\",\"service\":\"dxdiag\"}".to_string(),
        ),
        ("GET", "/api/modules") => Response::json(200, jobs::module_catalog_json()),
        ("GET", "/api/report") => {
            let selection = match Selection::parse(query_value(&request.query, "checks").unwrap_or("all")) {
                Ok(selection) => selection,
                Err(error) => return Response::error(400, error),
            };
            let report = crate::collector::collect(&selection);
            Response::json(200, report.to_json())
        }
        ("GET", "/api/storage/usage") => {
            let path = query_value(&request.query, "path").unwrap_or(".");
            let max_entries = query_value(&request.query, "max_entries")
                .and_then(|value| value.parse::<usize>().ok())
                .unwrap_or(5_000)
                .clamp(1, 20_000);
            let max_depth = query_value(&request.query, "max_depth")
                .and_then(|value| value.parse::<usize>().ok())
                .unwrap_or(32)
                .clamp(1, 64);
            match analyzer::analyze(Path::new(path), max_entries, max_depth) {
                Ok(report) => Response::json(200, report.to_json()),
                Err(error) => Response::error(400, error),
            }
        }
        ("GET", "/api/jobs/plan") => {
            let module = query_value(&request.query, "module").unwrap_or("");
            let operation = query_value(&request.query, "operation").unwrap_or("");
            let target = query_value(&request.query, "target").unwrap_or("");
            match jobs::plan_job(module, operation, target) {
                Ok(plan) => Response::json(200, plan.to_json()),
                Err(error) => Response::error(400, error),
            }
        }
        _ => Response::error(404, "resource not found"),
    }
}

fn write_response(stream: &mut TcpStream, response: Response) -> Result<(), String> {
    let reason = match response.status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        _ => "Error",
    };
    let headers = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src 'self'; base-uri 'none'; form-action 'self'\r\n\r\n",
        response.status,
        reason,
        response.content_type,
        response.body.len()
    );
    stream
        .write_all(headers.as_bytes())
        .and_then(|_| stream.write_all(&response.body))
        .map_err(|error| format!("cannot write response: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(method: &str, target: &str) -> Request {
        let (path, query) = parse_target(target).unwrap();
        Request {
            method: method.to_string(),
            path,
            query,
        }
    }

    #[test]
    fn decodes_query_values() {
        assert_eq!(url_decode("a%20b+c").unwrap(), "a b c");
        assert!(url_decode("%zz").is_err());
        let parsed = parse_target("/api/storage/usage?path=%2Ftmp&max_entries=10").unwrap();
        assert_eq!(parsed.0, "/api/storage/usage");
        assert_eq!(query_value(&parsed.1, "path"), Some("/tmp"));
    }

    #[test]
    fn health_and_unknown_routes_are_handled() {
        let health = route(&request("GET", "/api/health"));
        assert_eq!(health.status, 200);
        assert!(String::from_utf8(health.body).unwrap().contains("dxdiag"));
        let missing = route(&request("GET", "/not-found"));
        assert_eq!(missing.status, 404);
    }

    #[test]
    fn plan_route_returns_json_errors_for_invalid_modules() {
        let response = route(&request("GET", "/api/jobs/plan?module=unknown&operation=scan&target=/tmp"));
        assert_eq!(response.status, 400);
        assert!(String::from_utf8(response.body).unwrap().contains("unknown module"));
    }
}
