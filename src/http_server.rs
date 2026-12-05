use std::{
    collections::HashMap,
    env::current_dir,
    fs::{self},
    io::Write,
    net,
    path::PathBuf,
};

const MAX_HEADER: usize = 1024;
pub const CRLF: &'static str = "\r\n";
const ROOT_DIR: &'static str = "public";

#[derive(Clone, Copy)]
#[allow(unused)]
pub enum HTTPStatus {
    Ok = 200,
    BadRequest = 400,
    NotFound = 404,
    InternalServerError = 500,
}

#[derive(Clone, Copy, PartialEq)]
#[allow(unused)]
pub enum HTTPMethod {
    GET,
    POST,
}

pub struct HTTPHeader(String);

pub struct HTTPRequest {
    #[allow(dead_code)]
    pub method: HTTPMethod,
    pub target: String,
    pub queries: HashMap<String, String>,
    // pub version: String,
}

pub struct HTTPResponse {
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
        let mut raw_queries = target.split(['?', '&']);
        let Some(target) = raw_queries.next() else {
            eprintln!("failed to parse HTTP target");
            return Err(HTTPStatus::BadRequest);
        };
        let mut queries: HashMap<String, String> = HashMap::with_capacity(8);

        println!("target: {target}");
        'b: {
            if let Some(q) = raw_queries.next() {
                println!("query:");
                let mut q = q.split('=');
                let Some(key) = q.next() else { break 'b };
                let Some(value) = q.next() else { break 'b };
                // let query = HTTPQuery::new(key, value);
                println!("\t{key} = {value}");
                queries.insert(key.to_owned(), value.to_owned());
            }
        }

        for q in raw_queries {
            let mut q = q.split('=');
            let Some(key) = q.next() else { continue };
            let Some(value) = q.next() else { continue };
            // let query = HTTPQuery::new(key, value);
            println!("\t{key} = {value}");
            queries.insert(key.to_owned(), value.to_owned());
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
            queries,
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

    pub fn add_header(&mut self, key: &str, value: &str) {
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

    pub fn read_file(&mut self, path: &str) {
        let path = match HTTPResponse::validate_file(path) {
            Ok(validated) => {
                if validated.is_file() {
                    validated
                } else {
                    validated.join("index.html")
                }
            }
            Err((status, err)) => {
                eprintln!("{err}");
                self.status = status;
                self.data = Vec::with_capacity(0);
                return;
            }
        };

        self.data = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(err) => {
                eprintln!("error reading file {path:?}: {err}");
                self.status = HTTPStatus::InternalServerError;
                self.data = Vec::with_capacity(0);
                return;
            }
        };

        let content_type = match path
            .extension()
            .unwrap_or_default()
            .to_str()
            .unwrap_or_default()
        {
            "png" => "image/png",
            "jpg" => "image/jpg",
            "html" => "text/html",
            "css" => "text/css",
            "js" => "text/javascript",
            _ => "text/plain",
        };
        self.add_header("Content-Type", content_type)
    }

    pub fn send(&self, stream: &mut net::TcpStream) {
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
                print!("\t{}", h.0);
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
        // unsafe {
        //     println!(
        //         "\t{:?}",
        //         &String::from_utf8_unchecked(header[0..header_length].into())
        //     );
        // }

        stream
            .write_all(&header[0..header_length])
            .unwrap_or_else(|err| eprintln!("failed to write header: {err}"));

        stream
            .write_all(&self.data)
            .unwrap_or_else(|err| eprintln!("failed to write header: {err}"));
        // println!("response sent\n")
    }
}
