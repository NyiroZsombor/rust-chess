use std::{
    collections::HashMap,
    env::current_dir,
    fs::{self},
    io::{BufRead, BufReader, Write},
    net,
    path::PathBuf,
};

const MAX_HEADER: usize = 1024;
const CRLF: &'static str = "\r\n";
const ROOT_DIR: &'static str = "public";

#[derive(Clone, Copy)]
#[allow(unused)]
enum HTTPStatus {
    Ok = 200,
    BadRequest = 400,
    NotFound = 404,
    InternalServerError = 500,
}

#[derive(Clone, Copy)]
#[allow(unused)]
enum HTTPMethod {
    GET,
    POST,
}

struct HTTPHeader(String);

struct HTTPRequest {
    #[allow(dead_code)]
    pub method: HTTPMethod,
    pub target: String,
    pub querries: HashMap<String, String>,
    // pub version: String,
}

struct HTTPResponse {
    pub status: HTTPStatus,
    pub headers: Vec<HTTPHeader>,
    pub data: Vec<u8>,
}

impl HTTPStatus {
    fn as_str(&self) -> &'static str {
        match self {
            HTTPStatus::Ok => "Ok",
            HTTPStatus::BadRequest => "Bad Request",
            HTTPStatus::NotFound => "Not Found",
            HTTPStatus::InternalServerError => "Internal Server Error",
        }
    }
}

impl HTTPMethod {
    fn from_str(s: &str) -> Option<HTTPMethod> {
        Some(match s {
            "GET" => HTTPMethod::GET,
            "POST" => HTTPMethod::POST,
            _ => return None,
        })
    }
}

impl HTTPHeader {
    pub fn new(value: &str, key: &str) -> HTTPHeader {
        let mut header = String::with_capacity(value.len() + key.len() + 3);
        header += value;
        header += ": ";
        header += key;
        header += CRLF;

        HTTPHeader(header)
    }

    fn len(&self) -> usize {
        self.0.len()
    }
}

impl HTTPRequest {
    pub fn build<'a>(req_line: String) -> Result<HTTPRequest, HTTPStatus> {
        let Some(first_line) = req_line.strip_suffix(CRLF) else {
            eprintln!("failed to parse HTTP request");
            return Err(HTTPStatus::BadRequest);
        };

        println!("\nrequest:");
        println!("\t{first_line}");
        let mut first_line = first_line.split(' ');

        let Some(method) = first_line.next() else {
            eprintln!("failed to parse HTTP method");
            return Err(HTTPStatus::BadRequest);
        };
        let Some(method) = HTTPMethod::from_str(method) else {
            eprintln!("failed to parse HTTP method: invalid method");
            return Err(HTTPStatus::BadRequest);
        };

        let Some(target) = first_line.next() else {
            eprintln!("failed to parse HTTP target");
            return Err(HTTPStatus::BadRequest);
        };
        let mut raw_querries = target.split(['?', '&']);
        let Some(target) = raw_querries.next() else {
            eprintln!("failed to parse HTTP target");
            return Err(HTTPStatus::BadRequest);
        };
        let mut querries: HashMap<String, String> = HashMap::with_capacity(8);

        println!("target: {target}");
        'b: {
            if let Some(q) = raw_querries.next() {
                println!("querry:");
                let mut q = q.split('=');
                let Some(key) = q.next() else { break 'b };
                let Some(value) = q.next() else { break 'b };
                // let querry = HTTPQuerry::new(key, value);
                println!("\t{key} = {value}");
                querries.insert(key.to_owned(), value.to_owned());
            }
        }

        for q in raw_querries {
            let mut q = q.split('=');
            let Some(key) = q.next() else { continue };
            let Some(value) = q.next() else { continue };
            // let querry = HTTPQuerry::new(key, value);
            println!("\t{key} = {value}");
            querries.insert(key.to_owned(), value.to_owned());
        }

        #[allow(unused_variables)]
        let Some(version) = first_line.next() else {
            eprintln!("failed to parse HTTP version");
            return Err(HTTPStatus::BadRequest);
        };

        if let Some(_) = first_line.next() {
            eprintln!("failed to parse HTTP request");
            return Err(HTTPStatus::BadRequest);
        }

        Ok(HTTPRequest {
            method,
            target: String::from(target),
            querries,
            // version: String::from(version),
        })
    }
}

impl HTTPResponse {
    pub fn new(status: HTTPStatus) -> HTTPResponse {
        HTTPResponse {
            status,
            headers: Vec::new(),
            data: Vec::new(),
        }
    }

    fn add_header(&mut self, key: &str, value: &str) {
        self.headers.push(HTTPHeader::new(key, value));
    }

    fn validate_file(path: &str) -> Result<PathBuf, (HTTPStatus, String)> {
        let root = match current_dir() {
            Ok(pwd) => pwd,
            Err(err) => {
                return Err((
                    HTTPStatus::InternalServerError,
                    format!("failed to determine pwd: {err}"),
                ));
            }
        }
        .join(ROOT_DIR);

        let path = path.strip_prefix('/').ok_or((
            HTTPStatus::BadRequest,
            format!("failed to strip `/` for {path}"),
        ))?;
        let req = root.join(path);
        if let Err(err) = req.canonicalize() {
            return Err((
                HTTPStatus::BadRequest,
                format!("canonicalization failed for file {path}: {err}"),
            ));
        };

        if !req.starts_with(root) {
            return Err((
                HTTPStatus::BadRequest,
                format!("validation failed for file {path}"),
            ));
        }

        Ok(req)
    }

    fn read_file(&mut self, path: &str) {
        self.data = match HTTPResponse::validate_file(path) {
            Ok(validated) => {
                let suffixed = if validated.is_file() {
                    validated
                } else {
                    validated.join("index.html")
                };
                match fs::read(suffixed) {
                    Ok(bytes) => bytes,
                    Err(err) => {
                        eprintln!("error reading file {path}: {err}");
                        self.status = HTTPStatus::InternalServerError;
                        self.data = Vec::with_capacity(0);
                        return;
                    }
                }
            }
            Err((status, err)) => {
                eprintln!("{err}");
                self.status = status;
                self.data = Vec::with_capacity(0);
                return;
            }
        };
    }

    fn send(&self, stream: &mut net::TcpStream) {
        let mut status = String::from("HTTP/1.1 ");
        status += &(self.status as u16).to_string();
        status += " ";
        status += self.status.as_str();
        status += CRLF;

        print!("response:\n\t{}", status);

        stream
            .write_all(&status.into_bytes())
            .unwrap_or_else(|err| eprintln!("failed to write status: {err}"));

        let mut header: [u8; MAX_HEADER] = [0; MAX_HEADER];
        let mut header_length = 0;

        for h in self.headers.iter() {
            if header_length + h.len() < MAX_HEADER {
                header[header_length..header_length + h.len()].copy_from_slice(&h.0.as_bytes());
                header_length += h.len();
            } else {
                eprintln!("header capacity reached ({MAX_HEADER} bytes)");
                return; // TODO : maybe return Result::Err?
            }
        }
        if header_length + CRLF.len() < MAX_HEADER {
            header[header_length..header_length + CRLF.len()].copy_from_slice(CRLF.as_bytes());
            header_length += CRLF.len();
        } else {
            eprintln!("header capacity reached ({MAX_HEADER} bytes)");
            return; // TODO : maybe return Result::Err?
        }

        // println!("headers:\n{:02X?}", &header[0..header_length]);
        unsafe {
            println!(
                "\t{:?}",
                &String::from_utf8_unchecked(header[0..header_length].into())
            );
        }

        stream
            .write_all(&header[0..header_length])
            .unwrap_or_else(|err| eprintln!("failed to write header: {err}"));

        stream
            .write_all(&self.data)
            .unwrap_or_else(|err| eprintln!("failed to write header: {err}"));
        // println!("response sent\n")
    }
}

fn handle_connection(mut stream: net::TcpStream) {
    let mut buf_reader = BufReader::new(&stream);
    let mut req_line = String::with_capacity(64);
    if buf_reader.read_line(&mut req_line).unwrap_or(0) == 0 {
        eprintln!("failed read HTTP request");
        return;
    };

    let Ok(req) = HTTPRequest::build(req_line) else {
        let mut res = HTTPResponse::new(HTTPStatus::BadRequest);
        res.add_header("Content-Type", "text/html");
        res.add_header("Content-Length", &res.data.len().to_string());

        res.send(&mut stream);
        return;
    };
    let mut res = HTTPResponse::new(HTTPStatus::Ok);

    // let mut i = 0;
    loop {
        let mut line = String::with_capacity(64);
        if buf_reader.read_line(&mut line).unwrap_or(0) == 0 || line == CRLF {
            break;
        }
        // print!("{i}:\t{line}");
        // i += 1;
    }

    if req.target == "/" {
        res.add_header("Content-Type", "text/html");
        res.read_file("/index.html");
    } else if let Some(game_id) = req.querries.get("game_id")
        && req.target == "/game"
    {
        res.add_header("Content-Type", "text/plain");
        res.data
            .extend_from_slice(format!("game {game_id}").as_bytes());
    } else {
        if req.target.ends_with(".png") {
            res.add_header("Content-Type", "image/png");
            res.read_file(&req.target);
        } else if req.target.ends_with(".jpg") {
            res.add_header("Content-Type", "image/jpg");
            res.read_file(&req.target);
        } else if req.target.ends_with(".html") {
            res.add_header("Content-Type", "text/html");
            res.read_file(&req.target);
        } else if req.target.ends_with(".css") {
            res.add_header("Content-Type", "text/css");
            res.read_file(&req.target);
        } else if req.target.ends_with(".js") {
            res.add_header("Content-Type", "text/javascript");
            res.read_file(&req.target);
        } else {
            res.add_header("Content-Type", "text/html");
            res.read_file(&req.target);
        }
    }

    res.add_header("Content-Length", &res.data.len().to_string());

    res.send(&mut stream);
}

fn main() {
    let host = "localhost:5000";
    let listener = net::TcpListener::bind(host).unwrap_or_else(|err| {
        eprintln!("failed to bind listener: {err}");
        std::process::exit(1);
    });

    println!("listening on {host}...");

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => handle_connection(stream),
            Err(err) => {
                eprintln!("failed to accept stream: {err}");
            }
        }
    }
}
