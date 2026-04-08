mod peers;
use crate::peers::*;
use percent_encoding::{NON_ALPHANUMERIC, percent_encode};
use sha1::Digest;
use std::env;
use std::fs;

static mut START_OF_INFO: usize = 0;
static mut END_OF_INFO: usize = 0;
static mut START_OF_PIECES: usize = 0;
static mut END_OF_PIECES: usize = 0;

#[allow(dead_code)]
fn decode_bencoded_value(encoded_value: &[u8], current_index: usize) -> (serde_json::Value, usize) {
    match encoded_value[current_index] {
        b'0'..=b'9' => {
            let (index, bytes) = handle_strings(encoded_value, current_index);

            let value = match String::from_utf8(bytes.clone()) {
                Ok(s) => serde_json::Value::String(s),
                Err(_) => serde_json::Value::Array(
                    bytes
                        .into_iter()
                        .map(|b| serde_json::Value::from(b))
                        .collect(),
                ),
            };

            (value, index)
        }
        b'i' => {
            let (index, num) = handle_ints(encoded_value, current_index);
            (serde_json::Value::from(num), index)
        }
        b'l' => {
            let (index, list) = handle_lists(encoded_value, current_index);
            (list, index)
        }
        b'd' => {
            let (index, dict) = handle_dicts(encoded_value, current_index);
            (dict, index)
        }
        _ => panic!("Unknown bencode character at line {}", current_index + 1),
    }
}

fn handle_strings(encoded_value: &[u8], mut index: usize) -> (usize, Vec<u8>) {
    let mut number: Vec<u8> = Vec::new();
    while b'0' <= encoded_value[index] && encoded_value[index] <= b'9' {
        number.push(encoded_value[index]);
        index += 1;
    }

    if encoded_value[index] != b':' {
        panic!("Expected : after finding length of string")
    }
    index += 1;

    let num: usize = std::str::from_utf8(&number).unwrap().parse().unwrap();

    let start = index;
    let end = start + num;

    (end, encoded_value[start..end].to_vec())
}
fn handle_ints(encoded_value: &[u8], mut index: usize) -> (usize, i64) {
    index += 1;
    let mut number: Vec<u8> = Vec::new();

    while encoded_value[index] != b'e' {
        number.push(encoded_value[index]);
        index += 1;
    }

    let str_value = str::from_utf8(&number).unwrap();
    let value: i64 = str_value.parse().unwrap();
    index += 1;

    (index, value)
}
fn handle_lists(list: &[u8], mut index: usize) -> (usize, serde_json::Value) {
    index += 1;
    let mut v = Vec::new();
    while list[index] != b'e' {
        let (value, new_start) = decode_bencoded_value(list, index);
        v.push(value);
        index = new_start;
    }

    index += 1;

    (index, serde_json::Value::Array(v))
}
fn handle_dicts(dict: &[u8], mut index: usize) -> (usize, serde_json::Value) {
    index += 1;

    let mut v = serde_json::Map::new();
    while dict[index] != b'e' {
        let (key_value, c_index) = decode_bencoded_value(dict, index);
        index = c_index;

        let key = match key_value {
            serde_json::Value::String(s) => s,
            _ => panic!("Key is not a string!"),
        };

        if key == "info" {
            unsafe { START_OF_INFO = index }
        }

        if key == "pieces" {
            unsafe { START_OF_PIECES = index }
        }

        let (value, new_index) = decode_bencoded_value(dict, index);
        if key == "info" {
            unsafe { END_OF_INFO = new_index }
        }
        if key == "pieces" {
            unsafe { END_OF_PIECES = new_index }
        }
        index = new_index;

        v.insert(key, value);
    }

    index += 1;
    (index, serde_json::Value::Object(v))
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = env::args().collect();
    let command = &args[1]; // decode, info, peers, handshake, download_piece
    let get_url_response: Vec<(u8, u8, u8, u8, u16)>;

    // za komande koje nisu download_piece, target_torrent je args[2]
    if command != "download_piece" {
        let target_torrent = &args[2];
        let byte_read = fs::read(target_torrent).expect("Couldn't read the torrent file");
        let (torrent_info, _) = decode_bencoded_value(&byte_read, 0);
        let hash_info_byte = &byte_read[unsafe { START_OF_INFO }..unsafe { END_OF_INFO }];
        let peer_id = b"-VV0001-123456789012";
        let peer_id_str = "-VV0001-123456789012".to_string();

        if command == "decode" {
            let byte = target_torrent.as_bytes();
            let mut index = 0;
            while index < byte.len() {
                let (decoded_value, new_index) = decode_bencoded_value(byte, index);
                println!("{}", decoded_value);
                index = new_index;
            }
        } else if command == "info" {
            println!(
                "Tracker URL: {}\nLength: {}",
                torrent_info["announce"].as_str().unwrap(),
                torrent_info["info"]["length"]
            );
            let slice_for_hash = &byte_read[unsafe { START_OF_INFO }..unsafe { END_OF_INFO }];
            let hash = sha1::Sha1::digest(slice_for_hash);
            let hex = hex::encode(hash);
            println!("Info Hash: {}", hex.as_str());

            println!("Piece Length: {}", torrent_info["info"]["piece length"]);
            let pieces = &byte_read[unsafe { START_OF_PIECES }..unsafe { END_OF_PIECES }];
            let hex2 = hex::encode(pieces);
            println!("Piece hashes: {}", hex2.as_str());
        } else if command == "peers" {
            let sha1_info_hash = sha1::Sha1::digest(hash_info_byte);
            let encoded = percent_encode(&sha1_info_hash, NON_ALPHANUMERIC).to_string();
            let length = torrent_info["info"]["length"].as_i64().unwrap();
            get_url_response = handle_peers(
                torrent_info["announce"].as_str().unwrap(),
                encoded,
                length,
                peer_id_str,
            )
                .await
                .unwrap();
            for (a, b, c, d, port) in &get_url_response {
                println!("{}.{}.{}.{}:{}", a, b, c, d, port);
            }
        } else if command == "handshake" {
            let sha1_info_hash = sha1::Sha1::digest(hash_info_byte);
            let encoded = percent_encode(&sha1_info_hash, NON_ALPHANUMERIC).to_string();
            let length = torrent_info["info"]["length"].as_i64().unwrap();
            get_url_response = handle_peers(
                torrent_info["announce"].as_str().unwrap(),
                encoded,
                length,
                peer_id_str,
            )
                .await
                .unwrap();
            let tcp_response = peer_handshake(get_url_response, &sha1_info_hash, peer_id)
                .await
                .unwrap();
            let peer_id_bytes = &tcp_response[48..68];
            println!(
                "Peer ID: {}",
                peer_id_bytes
                    .iter()
                    .map(|b| format!("{:02x}", b))
                    .collect::<String>()
            );
        }
    }
    else if command == "download_piece" {
        // args[2] = output_path, args[3] = torrent_path, args[4] = piece_index
        let output_path = &args[3];
        let torrent_path = &args[4];
        let piece_index: u32 = args[5].parse().unwrap();

        let byte_read = fs::read(torrent_path).expect("Couldn't read torrent file");
        let (torrent_info, _) = decode_bencoded_value(&byte_read, 0);
        let hash_info_byte = &byte_read[unsafe { START_OF_INFO }..unsafe { END_OF_INFO }];
        let info_hash = sha1::Sha1::digest(hash_info_byte);

        let total_length = torrent_info["info"]["length"].as_u64().unwrap() as u32;
        let piece_length_standard = torrent_info["info"]["piece length"].as_u64().unwrap() as u32;
        let num_pieces = (total_length + piece_length_standard - 1) / piece_length_standard;

        let piece_length = if piece_index == num_pieces - 1 {
            total_length - piece_index * piece_length_standard
        } else {
            piece_length_standard
        };

        let tracker_url = torrent_info["announce"].as_str().unwrap();
        let peer_id = b"-VV0001-123456789012";

        let peers = handle_peers(
            tracker_url,
            percent_encode(&info_hash, NON_ALPHANUMERIC).to_string(),
            torrent_info["info"]["length"].as_i64().unwrap(),
            String::from_utf8(peer_id.to_vec()).unwrap(),
        )
            .await
            .unwrap();

        let downloaded_piece =
            handle_peer_tcp(peers, &info_hash, peer_id, piece_index, piece_length)
                .await
                .unwrap();
        fs::write(output_path, downloaded_piece).expect("Couldn't write downloaded piece");

        println!("Piece {} downloaded to {}", piece_index, output_path);
    } else {
        println!("unknown command: {}", command)
    }
}
