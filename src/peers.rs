use crate::decode_bencoded_value;
use anyhow::Result;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use url;

#[derive(Debug)]
#[allow(dead_code)]
pub enum PeerMessages {
    Choke,         //no payload
    Unchoke,       //no payload
    Interested,    //no payload
    NotInterested, //no payload
    Have(u32),
    Bitfield(Vec<u8>),
    Request {
        index: u32,
        begin: u32,
        length: u32,
    },
    Piece {
        index: u32,
        begin: u32,
        block: Vec<u8>,
    },
    Cancel {
        index: u32,
        begin: u32,
        length: u32,
    },
}

pub async fn handle_peers(
    link_tracker: &str,
    info_hash: String,
    total_length: i64,
    peer_id: String,
) -> Result<Vec<(u8, u8, u8, u8, u16)>> {
    let mut url = url::Url::parse(link_tracker)?;
    let query = format!(
        "info_hash={}&peer_id={}&port=6881&uploaded=0&downloaded=0&left={}&compact=1",
        info_hash, peer_id, total_length
    );

    url.set_query(Some(&query));
    let res = reqwest::get(url).await?;

    let (x, _y) = decode_bencoded_value(&res.bytes().await?, 0);

    let peers_bytes: Vec<u8> = match &x["peers"] {
        serde_json::Value::String(s) => s.clone().into_bytes(),
        serde_json::Value::Array(arr) => arr.iter().map(|v| v.as_u64().unwrap() as u8).collect(),
        _ => panic!("Expected peers to be string or byte array"),
    };

    let ip_and_port = give_ip_port(&peers_bytes);
    Ok(ip_and_port)
}

pub fn give_ip_port(peers_bytes: &[u8]) -> Vec<(u8, u8, u8, u8, u16)> {
    let mut peers = Vec::new();
    for chunk in peers_bytes.chunks_exact(6) {
        let ip = &chunk[0..4];
        let port = u16::from_be_bytes([chunk[4], chunk[5]]);
        peers.push((ip[0], ip[1], ip[2], ip[3], port));
    }
    peers
}

fn build_request(index: u32, begin: u32, length: u32) -> Vec<u8> {
    let mut req = Vec::new();

    // length (uvek 13)
    req.extend_from_slice(&13u32.to_be_bytes());

    // id = 6 (REQUEST)
    req.push(6);

    // payload
    req.extend_from_slice(&index.to_be_bytes());
    req.extend_from_slice(&begin.to_be_bytes());
    req.extend_from_slice(&length.to_be_bytes());

    req
}

pub async fn handle_peer_tcp(
    ip_and_port: Vec<(u8, u8, u8, u8, u16)>,
    info_hash: &[u8],
    peer_id: &[u8],
    piece_index: u32,
    piece_length: u32
) -> Result<Vec<u8>> {
    let (a, b, c, d, port) = ip_and_port[0];
    let ipv4 = Ipv4Addr::new(a, b, c, d);
    let connector = SocketAddr::new(IpAddr::from(ipv4), port);
    let byte_reserved: &[u8] = &[0, 0, 0, 0, 0, 0, 0, 0];

    let mut buffer: Vec<u8> = Vec::new();
    buffer.push(19);
    let protocol = "BitTorrent protocol".as_bytes();
    buffer.extend_from_slice(protocol);
    buffer.extend_from_slice(byte_reserved);
    buffer.extend_from_slice(info_hash);
    buffer.extend_from_slice(peer_id);

    let mut stream = TcpStream::connect(connector).await?;
    stream
        .write_all(&buffer)
        .await
        .expect("Couldn't write to stream");

    let mut response = vec![0u8; 68];
    stream
        .read_exact(&mut response)
        .await
        .expect("Couldn't read from stream");


    let mut choked: bool = true;
    let mut current_begin: u32 = 0;
    let block_size: u32 = 16384;
    let mut downloaded: Vec<u8> = Vec::new();

    loop {
        let res = get_length_payload_id(&mut stream).await;

        if res.is_err() {
            println!("Peer zatvorio konekciju");
            break;
        }

        let (length, id_option, payload) = res.unwrap();
        if length == 0 {
            continue;
        }
        let id = id_option.unwrap();
        let message = get_message_type(length, id, &payload);

        match message {
            PeerMessages::Bitfield(_) => {
                println!("Poslat je bitfield, saljemo interested: ");
                let interested_buffer: [u8; 5] = [0, 0, 0, 1, 2];
                stream.write_all(&interested_buffer).await?;
                continue;
            }
            PeerMessages::Unchoke => {
                println!("Unchoke - peer nam dozvoljava da šaljemo requeste");
                choked = false;
                let remaining = piece_length - current_begin;
                if remaining > 0 {
                    let request_length = remaining.min(block_size);
                    let request = build_request(piece_index, current_begin, request_length);
                    stream.write_all(&request).await?;
                }
            }

            PeerMessages::Choke => {
                println!("Choke - peer nam NE dozvoljava da šaljemo requeste");
                choked = true;
            }
            PeerMessages::Have(index) => {
                println!("Peer ima piece: {}", index);
            }
            PeerMessages::Piece {
                index,
                begin,
                block,
            } => {
                println!(
                    "Dobio block -> index: {}, begin: {}, size: {}",
                    index,
                    begin,
                    block.len()
                );
                downloaded.extend_from_slice(&block);

                // pomeri offset
                current_begin += block.len() as u32;

                // stop (kad skinemo piece)
                if current_begin >= piece_length {
                    println!("Piece skinut!");
                    break;
                }
                //nastavlja se od novog offset-a
                if !choked {
                    let remaining = piece_length - current_begin;
                    if remaining > 0 {
                        let request_length = remaining.min(block_size);
                        let request = build_request(piece_index, current_begin, request_length);
                        stream.write_all(&request).await?;
                    }
                }
            }
            _ => println!("Nije poslat bitfield, ne saljemo interested!"),
        }
    }
    Ok(downloaded)
}

pub async fn peer_handshake(
    ip_and_port: Vec<(u8, u8, u8, u8, u16)>,
    info_hash: &[u8],
    peer_id: &[u8],
) -> Result<Vec<u8>> {
    let (a, b, c, d, port) = ip_and_port[0];
    let ipv4 = Ipv4Addr::new(a, b, c, d);
    let connector = SocketAddr::new(IpAddr::from(ipv4), port);

    let mut buffer: Vec<u8> = Vec::new();
    buffer.push(19);
    let protocol = "BitTorrent protocol".as_bytes();
    buffer.extend_from_slice(protocol);
    buffer.extend_from_slice(&[0u8; 8]); // reserved
    buffer.extend_from_slice(info_hash);
    buffer.extend_from_slice(peer_id);

    let mut stream = TcpStream::connect(connector).await?;
    stream.write_all(&buffer).await?;
    let mut response = vec![0u8; 68];
    stream.read_exact(&mut response).await?;

    Ok(response)
}

pub async fn get_length_payload_id(
    tcp_stream: &mut TcpStream,
) -> Result<(i32, Option<u8>, Vec<u8>)> {
    let mut length_bytes = [0u8; 4];
    tcp_stream.read_exact(&mut length_bytes).await?;
    let length = i32::from_be_bytes(length_bytes);

    if length == 0 {
        return Ok((0, None, vec![]));
    }

    let mut id_byte = [0u8; 1];
    tcp_stream.read_exact(&mut id_byte).await?;
    let id = id_byte[0];

    let payload_length = (length - 1) as usize;
    let mut payload = vec![0u8; payload_length];
    tcp_stream.read_exact(&mut payload).await?;

    Ok((length, Option::from(id), payload))
}
pub fn get_message_type(_length: i32, id: u8, payload: &[u8]) -> PeerMessages {
    let id_enum: PeerMessages = match id {
        0 => PeerMessages::Choke,
        1 => PeerMessages::Unchoke,
        2 => PeerMessages::Interested,
        3 => PeerMessages::NotInterested,
        4 => {
            let piece_index: u32 = u32::from_be_bytes(payload.try_into().expect("PIECE_INDEX"));
            PeerMessages::Have(piece_index)
        }
        5 => {
            let bitfield: Vec<u8> = payload.to_vec();
            PeerMessages::Bitfield(bitfield)
        }
        6 => {
            let index: u32 = u32::from_be_bytes(payload[0..4].try_into().expect("INDEX"));
            let begin: u32 = u32::from_be_bytes(payload[4..8].try_into().expect("BEGIN"));
            let length: u32 = u32::from_be_bytes(payload[8..12].try_into().expect("LENGTH"));
            PeerMessages::Request {
                index,
                begin,
                length,
            }
        }
        7 => {
            let index: u32 = u32::from_be_bytes(payload[0..4].try_into().expect("INDEX"));
            let begin: u32 = u32::from_be_bytes(payload[4..8].try_into().expect("BEGIN"));
            let block: Vec<u8> = payload[8..].to_vec();
            PeerMessages::Piece {
                index,
                begin,
                block,
            }
        }
        8 => {
            let index: u32 = u32::from_be_bytes(payload[0..4].try_into().expect("INDEX"));
            let begin: u32 = u32::from_be_bytes(payload[4..8].try_into().expect("BEGIN"));
            let length: u32 = u32::from_be_bytes(payload[8..12].try_into().expect("LENGTH"));
            PeerMessages::Cancel {
                index,
                begin,
                length,
            }
        }
        _ => {
            panic!("You didn't provide valid ID");
        }
    };

    id_enum
}
