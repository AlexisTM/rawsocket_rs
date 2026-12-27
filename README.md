# Rawsocket

Library to use raw sockets in Python. In Rust, use `pnet` directly and you can check how to use it in this library.

## Usage

```python
sock = RawSocket("eth0")
await sock.send(b"\xff" * 6, 0x88B5, b"hello")
packet = await sock.recv()  # .source, .destination, .ethertype, .payload
```

`send` and `recv` can run at the same time. See `examples/` for complete programs.

In Rust, `RawServer::spin` handles frames one at a time, in order. Use `spin_parallel(limit, callback)` to run up to `limit` callbacks at once, without ordering.

## Installation

Build and install into the active virtualenv with `maturin develop`. Needs Python 3.9 or newer.

### Linux

Raw sockets need root or `CAP_NET_RAW`. Without it, `RawSocket(...)` raises `PermissionError`.

### Windows

There are three requirements for building on Windows:

- You must use a version of Rust which uses the MSVC toolchain
- You must have WinPcap or npcap installed (tested with version [WinPcap 4.1.3](https://www.winpcap.org/install/)) (If using [npcap SDK](https://npcap.com/dist/npcap-sdk-1.15.zip), make sure to install with the "Install Npcap in WinPcap API-compatible Mode")
- You need to set `Packet.lib` the `%LIB%/$Env:LIB` environment variables. For the 64 bit toolchain it is in `WpdPack/Lib/x64/Packet.lib`, for the 32 bit toolchain, it is in `WpdPack/Lib/Packet.lib`.
