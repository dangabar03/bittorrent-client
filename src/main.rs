mod peers;

use crate::peers::*;
use sha1::Digest;
use std::env;
use std::fs;
use percent_encoding::{percent_encode, NON_ALPHANUMERIC};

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
                Err(_) => {
                    serde_json::Value::Array(
                        bytes.into_iter().map(|b| serde_json::Value::from(b)).collect()
                    )
                }
            };

            (value, index)
        }
        // b'0'..=b'9' => {
        //     let (index, str) = handle_strings(encoded_value, current_index);
        //     (serde_json::Value::String(str), index)
        // }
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
// fn handle_strings(encoded_value: &[u8], mut index: usize) -> (usize, String) {
//     let mut number: Vec<u8> = Vec::new();
//     while b'0' <= encoded_value[index] && encoded_value[index] <= b'9' {
//         number.push(encoded_value[index]);
//         index += 1;
//     }
//
//     if encoded_value[index] != b':' {
//         panic!("Expected : after finding length of string")
//     }
//     index += 1;
//
//     let to_string = std::str::from_utf8(&number).unwrap();
//     let num: usize = to_string.parse().unwrap();
//
//     let start = index;
//     let end = start + num;
//     let val = &encoded_value[start..end];
//
//     let final_str = String::from_utf8_lossy(val).to_string();
//
//     (end, final_str)
// }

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
    index += 1; // preskoči 'd'

    let mut v = serde_json::Map::new();
    while dict[index] != b'e' {
        // prvo čitamo key
        let (key_value, key_index) = decode_bencoded_value(dict, index); // CHANGED: promenjeno ime iz c_index u key_index
        let key = match key_value {
            serde_json::Value::String(s) => s,
            _ => panic!("Key is not a string!"),
        };

        // value počinje odmah nakon key, tj. key_index
        let (value, value_index) = decode_bencoded_value(dict, key_index); // CHANGED: prosleđujemo key_index, a ne index

        // beležimo info/pieces indekse ako treba
        if key == "info" {
            unsafe { START_OF_INFO = key_index; END_OF_INFO = value_index; } // CHANGED: objedinjeno
        }
        if key == "pieces" {
            unsafe { START_OF_PIECES = key_index; END_OF_PIECES = value_index; } // CHANGED: objedinjeno
        }

        // ubaci u dict
        v.insert(key, value);

        // tek sada pomeramo index na kraj value
        index = value_index; // CHANGED: pomeramo index tek posle value
    }

    index += 1; // preskoči 'e'
    (index, serde_json::Value::Object(v))
}
// fn handle_dicts(dict: &[u8], mut index: usize) -> (usize, serde_json::Value) {
//     index += 1;
//
//     let mut v = serde_json::Map::new();
//     while dict[index] != b'e' {
//         let (key_value, c_index) = decode_bencoded_value(dict, index);
//         index = c_index;
//
//         let key = match key_value {
//             serde_json::Value::String(s) => s,
//             _ => panic!("Key is not a string!"),
//         };
//
//         if key == "info" {
//             unsafe { START_OF_INFO = index }
//         }
//
//         if key == "pieces" {
//             unsafe { START_OF_PIECES = index }
//         }
//
//         let (value, new_index) = decode_bencoded_value(dict, index);
//         if key == "info" {
//             unsafe { END_OF_INFO = new_index }
//         }
//         if key == "pieces" {
//             unsafe { END_OF_PIECES = new_index }
//         }
//         index = new_index;
//
//         v.insert(key, value);
//     }
//
//     index += 1;
//     (index, serde_json::Value::Object(v))
// }

// Usage: your_program.sh decode "<encoded_value>"
#[tokio::main]
async fn main() {
    let args: Vec<String> = env::args().collect();
    let command = &args[1];
    let mut index = 0;
    let target_torrent = &args[2];
    let file_exists = std::path::Path::new(target_torrent).exists();

    if !file_exists && command == "decode" {
        println!("{}", serde_json::json!({}));
        return;
    }

    let byte_read = if file_exists {
        fs::read(target_torrent).unwrap()
    } else {
        Vec::new()
    };
    // let byte_read = fs::read(target_torrent).expect("Couldn't read the file");
    let (a, b) = decode_bencoded_value(&byte_read, index);

    if command == "decode" {
        eprintln!("Logs from your program will appear here!");

        let encoded_value = &args[2];
        let byte = encoded_value.as_bytes();
        let mut index = 0;

        while index < byte.len() {
            let (decoded_value, new_index) = decode_bencoded_value(byte, index);
            println!("{}", decoded_value);
            index = new_index;
        }
    } else if command == "info" {
        while index < byte_read.len() {
            index = b;
            println!(
                "Tracker URL: {}\nLength: {}",
                a["announce"].as_str().unwrap(),
                a["info"]["length"]
            );
            let slice_for_hash = &byte_read[unsafe { START_OF_INFO }..unsafe { END_OF_INFO }];
            let hash = sha1::Sha1::digest(slice_for_hash);
            let hex = hex::encode(hash);
            println!("Info Hash: {}", hex.as_str());

            println!("Piece Length: {}", a["info"]["piece length"]);
            let pieces = &byte_read[unsafe { START_OF_PIECES }..unsafe { END_OF_PIECES }];

            let hex2 = hex::encode(pieces);
            println!("Piece hashes: {}", hex2.as_str());
        }
    } else if command == "peers" {
        let hash_info_byte = &byte_read[unsafe { START_OF_INFO }..unsafe { END_OF_INFO }];
        let sha1_info_hash = sha1::Sha1::digest(hash_info_byte);
        let encoded = percent_encode(&sha1_info_hash, NON_ALPHANUMERIC).to_string();
        let length = a["info"]["length"].as_i64().unwrap();
        let _get_url_response = handle_peers
            (a["announce"].as_str().unwrap(), encoded, length).await.unwrap();
    } else {
        println!("unknown command: {}", args[1])
    }
}
