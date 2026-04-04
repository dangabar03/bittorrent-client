use anyhow::{Result};
use url;
use crate::decode_bencoded_value;

pub async fn handle_peers(link_tracker: &str, info_hash: String, total_length: i64) -> Result<()> {
    let mut url = url::Url::parse(link_tracker)?;
    let query = format!(
        "info_hash={}&peer_id=VasilijeVuksanovic12&port=6881&uploaded=0&downloaded=0&left={}&compact=1",
        info_hash,
        total_length
    );

    url.set_query(Some(&query));

    let res = reqwest::get(url).await?;

    let (x, _y) = decode_bencoded_value(&res.bytes().await?, 0);

    // let peers_bytes: &[u8] = match &x["peers"] {
    //     serde_json::Value::String(s) => s.as_bytes(),
    //     _ => panic!("Expected peers to be a string"),
    // };
    let peers_bytes: Vec<u8> = match &x["peers"] {
        serde_json::Value::String(s) => s.clone().into_bytes(),
        serde_json::Value::Array(arr) => {
            arr.iter()
                .map(|v| v.as_u64().unwrap() as u8)
                .collect()
        }
        _ => panic!("Expected peers to be string or byte array"),
    };

    for chunk in peers_bytes.chunks_exact(6) {
        let ip = &chunk[0..4];
        let port = u16::from_be_bytes([chunk[4], chunk[5]]);

        println!("{}.{}.{}.{}:{}", ip[0], ip[1], ip[2], ip[3], port);
    }
    Ok(())
}
