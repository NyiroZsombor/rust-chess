use std::{
    io::{BufRead, BufReader},
    net,
};

use chess::http_server::*;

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

    if req.target.starts_with("/api") {
        if req.target == "/api/game/new_game" && req.method == HTTPMethod::POST {
            res.add_header("Content-Type", "text/plain");
            res.data.extend_from_slice("given".as_bytes());
        }
    } else if req.target == "/" {
        res.read_file("/index.html");
    } else if req.target == "/game" {
        match req.queries.get("game_id") {
            Some(game_id) => {
                if game_id == "ABCD1234" {
                    res.read_file("/game");
                } else {
                    res.status = HTTPStatus::BadRequest;
                    res.add_header("Content-Type", "text/plain");
                    res.data
                        .extend_from_slice("requested game does not exist".as_bytes());
                }
            }
            None => {
                res.read_file("/game");
            }
        }
    } else {
        res.read_file(&req.target);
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
