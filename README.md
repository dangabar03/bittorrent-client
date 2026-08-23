# BitTorrent Client in Rust

> **Note**
>
> This project was developed while completing the Codecrafters **"Build Your Own BitTorrent"** challenge. The challenge served as a roadmap for progressively implementing the BitTorrent protocol, while the entire implementation was written from scratch without using existing BitTorrent libraries.

## Overview

This project is an educational implementation of the BitTorrent protocol written in Rust.

Rather than focusing on production-ready performance, the goal is to understand how BitTorrent works internally by implementing each stage of the protocol from scratch.

## Architecture

```text
                 +--------------------+
                 |   .torrent File    |
                 +---------+----------+
                           |
                           v
                  Bencode Decoder
                           |
                           v
                  Torrent Metadata
                           |
                           v
                 Calculate Info Hash
                           |
                           v
               Tracker Communication
                           |
                           v
                   Peer Discovery
                           |
                           v
                 TCP Peer Handshake
                           |
                           v
               Download Piece (Blocks)
                           |
                           v
                 Downloaded Piece Data
```

## Features

- ✅ Decode bencoded strings
- ✅ Decode bencoded integers
- ✅ Decode bencoded lists
- ✅ Decode bencoded dictionaries
- ✅ Parse `.torrent` files
- ✅ Calculate the SHA-1 info hash
- ✅ Extract piece hashes from torrent metadata
- ✅ Communicate with BitTorrent trackers
- ✅ Discover peers
- ✅ Perform the BitTorrent peer handshake
- ✅ Download an individual piece in blocks

## Technologies

- Rust
- Tokio
- Reqwest
- SHA-1
- Serde JSON

---

# Running the Project

## Prerequisites

- Rust
- Cargo
- Internet connection
- A valid `.torrent` file

Clone the repository:

```bash
git clone https://github.com/dangabar03/bittorrent-client.git
cd bittorrent-client
```

Build the project:

```bash
cargo build --release
```

---

## Available Commands

### Decode Bencode

```bash
cargo run -- decode "5:hello"
```

---

### Inspect Torrent Metadata

```bash
cargo run -- info sample.torrent
```

Displays:

- Tracker URL
- File length
- Piece length
- Info hash
- Piece hashes

---

### Discover Peers

```bash
cargo run -- peers sample.torrent
```

Contacts the tracker and prints available peers.

---

### Perform a Handshake

```bash
cargo run -- handshake sample.torrent <peer-ip>:<port>
```

Example:

```bash
cargo run -- handshake sample.torrent 188.119.61.177:6881
```

---

### Download a Piece

```bash
cargo run -- download_piece -o piece.bin sample.torrent 0
```

Downloads the selected piece from a peer and saves it as `piece.bin`.

---

## What I Learned

This project helped me better understand:

- Binary protocol parsing
- TCP socket communication
- Asynchronous programming with Tokio
- SHA-1 hashing
- Peer-to-peer networking
- Reading and implementing protocol specifications (BEP 3)
- Working with raw byte streams
- Building network applications from scratch

## Project Structure

```text
src/
├── main.rs          # CLI entry point
├── peers.rs         # Peer communication
├── torrent.rs       # Torrent metadata parsing
├── bencode.rs       # Bencode decoder
└── ...
```

## Current Status

The client currently implements the core stages of the BitTorrent protocol:

- Torrent parsing
- Tracker communication
- Peer discovery
- Peer handshake
- Downloading an individual piece

The next milestone is supporting complete torrent downloads by requesting, verifying, and assembling every piece of the file.

## Roadmap

- [x] Bencode decoder
- [x] Torrent parser
- [x] Calculate info hash
- [x] Tracker communication
- [x] Peer discovery
- [x] Peer handshake
- [x] Download individual piece
- [ ] Download complete torrent
- [ ] Verify downloaded pieces using SHA-1

## References

- BitTorrent Protocol Specification (BEP 3)
- RFC 1738 / URL Encoding
- Tokio Documentation
- Rust Standard Library
- Codecrafters — Build Your Own BitTorrent
