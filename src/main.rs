use std::net::{TcpListener, TcpStream};
use std::io::{Read, Write};
use sha1::{Sha1, Digest};
use base64::Engine;

fn main() {
    let listener = TcpListener::bind("127.0.0.1:8080").unwrap();
    println!("WebSocket server listening on port 8080");

    for stream in listener.incoming() {
        let stream = stream.unwrap();
        handle_client(stream);  // ← call the handler!
    }
}

fn handle_client(mut stream: TcpStream) {
    // Read the HTTP request
    let mut buffer = [0u8; 4096];
    let n = stream.read(&mut buffer).unwrap();
    let request = String::from_utf8_lossy(&buffer[..n]);
    //lossy for invalid utf-8
    println!("Received:\n{}", request);

    // Find the WebSocket key in the headers
    let key = extract_websocket_key(&request);
    
    if let Some(key) = key {
        // Compute the accept value
        let accept = compute_accept_key(&key);
        
        // Send the upgrade response
        let response = format!(
            "HTTP/1.1 101 Switching Protocols\r\n\
             Upgrade: websocket\r\n\
             Connection: Upgrade\r\n\
             Sec-WebSocket-Accept: {}\r\n\r\n",
            accept
        );
        
        stream.write_all(response.as_bytes()).unwrap();
        println!("Handshake complete!");
        
        // Connection is now WebSocket - handle frames
        handle_websocket(stream);
    }
}
//borrow the req by pointer
fn extract_websocket_key(request: &str) -> Option<String> {
    for line in request.lines() {
        if line.to_lowercase().starts_with("sec-websocket-key:") {
            return Some(line.split(':').nth(1)?.trim().to_string());
        }
    }
    None
}
fn compute_accept_key(key: &str) -> String {
    const MAGIC: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
    
    // Step 1: Concatenate key + magic string
    let combined = format!("{}{}", key, MAGIC);
    
    // Step 2: SHA-1 hash
    let mut hasher = Sha1::new();
    hasher.update(combined.as_bytes());
    let hash = hasher.finalize();
    
    // Step 3: Base64 encode
    base64::engine::general_purpose::STANDARD.encode(&hash)
}

fn handle_websocket(mut stream: TcpStream) {
    println!("Ready for WebSocket frames...");

    let mut buffer = [0u8; 4096];
    loop {
        match stream.read(&mut buffer) {
            Ok(0) => {
                println!("Client disconnected");
                break;
            }
            Ok(n) => {
                if let Some(message) = parse_frame(&buffer[..n]) {
                    println!("Received: {}", message);

                    // Echo it back
                    let response = build_frame(&message);
                    stream.write_all(&response).unwrap();
                    println!("Sent: {}", message);
                }
            }
            Err(_) => break,
        }
    }
}
fn parse_frame(data: &[u8]) -> Option<String> {
    if data.len() < 2 {
        return None;
    }

    let opcode = data[0] & 0x0F;
    let masked = (data[1] & 0x80) != 0;
    let payload_len = (data[1] & 0x7F) as usize;

    // Close frame
    if opcode == 8 {
        println!("Received close frame");
        return None;
    }

    // Only handle text frames
    if opcode != 1 {
        println!("Ignoring opcode {}", opcode);
        return None;
    }

    if !masked {
        println!("Client frames must be masked");
        return None;
    }

    // Simple case: payload < 126 bytes
    if payload_len >= 126 {
        println!("Long payload not implemented");
        return None;
    }

    let mask = &data[2..6];//borrow
    let payload = &data[6..6 + payload_len];//borrow

    // Unmask with XOR
    let unmasked: Vec<u8> = payload
        .iter()
        .enumerate()
        .map(|(i, byte)| byte ^ mask[i % 4])
        .collect();

    String::from_utf8(unmasked).ok()
}

fn build_frame(message: &str) -> Vec<u8> {
    let mut frame = Vec::new();
    let payload = message.as_bytes();

    // Byte 0: FIN=1, opcode=1 (text)
    frame.push(0x81);

    // Byte 1: mask=0, length
    frame.push(payload.len() as u8);

    // Payload (server doesn't mask)
    frame.extend_from_slice(payload);

    frame
}
