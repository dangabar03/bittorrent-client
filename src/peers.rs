use crate::decode_bencoded_value;
use anyhow::Result;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use url;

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

pub async fn handle_peer_tcp(
    ip_and_port: Vec<(u8, u8, u8, u8, u16)>,
    info_hash: &[u8],
    peer_id: &[u8],
) ->  Result<Vec<u8>>{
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

    let slice_peer_id_response = response[48..68].to_vec();

    Ok(slice_peer_id_response)
}
