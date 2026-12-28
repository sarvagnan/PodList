//! HTTP exchanged with local paired test servers.
use serde_json::Value;
use std::io::{self, BufRead, Write};

pub struct Request {
    pub method: String,
    pub path: String,
    pub auth: String,
    pub upgrade: bool,
    pub websocket_key: Option<String>,
    pub body: Value,
}

pub fn request(reader: &mut impl BufRead) -> io::Result<Option<Request>> {
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        // Closed without asking for anything, as a live connection is when the app quits.
        return Ok(None);
    }
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();
    let mut length = 0;
    let mut auth = String::new();
    let mut upgrade = false;
    let mut websocket_key = None;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 {
            return Ok(None);
        }
        if header == "\r\n" {
            break;
        }
        let (name, value) = header.split_once(':').unwrap_or((&header, ""));
        let value = value.trim();
        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = value.parse().unwrap_or(0),
            "authorization" => auth = value.to_string(),
            "upgrade" => upgrade = true,
            "sec-websocket-key" => websocket_key = Some(value.to_owned()),
            _ => {}
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    Ok(Some(Request {
        method,
        path,
        auth,
        upgrade,
        websocket_key,
        body: serde_json::from_slice(&body).unwrap_or_default(),
    }))
}

pub enum Connection {
    Close,
    KeepAlive,
}

pub fn reply(
    mut out: impl Write,
    (status, value): (u16, Value),
    connection: Connection,
) -> io::Result<()> {
    let text = if status == 204 {
        String::new()
    } else {
        value.to_string()
    };
    let connection = match connection {
        Connection::Close => "Connection: close\r\n",
        Connection::KeepAlive => "",
    };
    write!(
        out,
        "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nX-PodList-Pairing: paired\r\n{connection}\r\n{text}",
        text.len()
    )?;
    out.flush()
}
