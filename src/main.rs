use std::env;
// Available if you need it!
// use serde_bencode

#[allow(dead_code)]
fn decode_bencoded_value(encoded_value: &str) -> serde_json::Value {
    // If encoded_value starts with a digit, it's a number
    let (decoded_value, _rest) = handle_decoding(&encoded_value);
    decoded_value
}

fn handle_decoding(encoded_value: &str) -> (serde_json::Value, &str) {
    if encoded_value.chars().next().unwrap().is_ascii_digit() {
        // Example: "5:hello" -> "hello"
        let colon_index = encoded_value.find(':').unwrap();
        let number_string = &encoded_value[..colon_index];
        let number = number_string.parse::<usize>().unwrap();
        let string = &encoded_value[colon_index + 1..colon_index + 1 + number];
        (
            serde_json::Value::String(string.to_string()),
            &encoded_value[colon_index + 1 + number..encoded_value.len()],
        )
    } else if encoded_value.starts_with('i') {
        let position = encoded_value.find('e').unwrap();
        let str_number = &encoded_value[1..position];
        let converted_number: i64 = str_number.parse().expect("Not valid number");
        (
            serde_json::Value::Number(converted_number.into()),
            &encoded_value[position + 1..encoded_value.len()],
        )
    } else if encoded_value.starts_with('d') {
        handle_dicts(&encoded_value[1..])
    } else if encoded_value.starts_with('l') {
        handle_lists(&encoded_value[1..])
    } else {
        panic!("Unhandled encoded value: {}", encoded_value)
    }
}

fn handle_dicts(dict: &str) -> (serde_json::Value, &str) {
    let mut d = dict;
    let mut map = serde_json::Map::new();
    while !d.is_empty() {
        if d.starts_with('e') {
            return (serde_json::Value::Object(map), &d[1..]);
        }
        let (key_value, after_key) = handle_decoding(d);

        let key = match key_value {
            serde_json::Value::String(s) => s,
            _ => panic!("This is not a string type of key.")
        };

        let (value, after_val) = handle_decoding(after_key);

        map.insert(key, value);
        d = after_val;
    }
    (serde_json::Value::Object(map), &d[1..])
}

fn handle_lists(list: &str) -> (serde_json::Value, &str) {
    let mut l = list;
    let mut vec: Vec<serde_json::Value> = Vec::new();
    while !l.is_empty() {
        if l.starts_with('e') {
            return (serde_json::Value::Array(vec), &l[1..]);
        }
        let (a, b) = handle_decoding(&l);
        vec.push(a);
        l = b;
    }

    (serde_json::Value::Array(vec), &l)
}

// Usage: your_program.sh decode "<encoded_value>"
fn main() {
    let args: Vec<String> = env::args().collect();
    let command = &args[1];

    if command == "decode" {
        // You can use print statements as follows for debugging, they'll be visible when running tests.
        eprintln!("Logs from your program will appear here!");

        // TODO: Uncomment the code below to pass the first stage
        let encoded_value = &args[2];
        let decoded_value = decode_bencoded_value(encoded_value);
        println!("{}", decoded_value.to_string());
    } else {
        println!("unknown command: {}", args[1])
    }
}
