# BitTorrent Client in Rust

A BitTorrent client built from scratch in Rust as part of the CodeCrafters challenge.

## Features
- Bencode decoding (strings, integers, lists, dictionaries)
- Torrent file parsing and info hash calculation
- Piece hash extraction
- Tracker communication and peer discovery
- BitTorrent peer handshake (TCP)
- Piece downloading with block pipelining and SHA-1 verification