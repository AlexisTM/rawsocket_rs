# Rawsocket

Library to use raw sockets in Python. In Rust, use `pnet` directly and you can check how to use it in this library.

## Installation

### Windows

There are three requirements for building on Windows:

- You must use a version of Rust which uses the MSVC toolchain
- You must have WinPcap or npcap installed (tested with version [WinPcap 4.1.3](https://www.winpcap.org/install/)) (If using [npcap SDK](https://npcap.com/dist/npcap-sdk-1.15.zip), make sure to install with the "Install Npcap in WinPcap API-compatible Mode")
- You need to set `Packet.lib` the `%LIB%/$Env:LIB` environment variables. For the 64 bit toolchain it is in `WpdPack/Lib/x64/Packet.lib`, for the 32 bit toolchain, it is in `WpdPack/Lib/Packet.lib`.
