#!/usr/bin/env python
import asyncio
import sys

from rawsocket import RawSocket, list_interfaces

BROADCAST = b"\xff" * 6
ETHERTYPE = 0x88B5  # Reserved for local experiments


async def main():
    if len(sys.argv) != 2:
        names = ", ".join(i.name for i in list_interfaces())
        sys.exit(f"usage: {sys.argv[0]} <interface>  (available: {names})")

    sock = RawSocket(sys.argv[1])
    await sock.send(BROADCAST, ETHERTYPE, b"Hello from asyncio!")
    print("Packet sent, waiting for one...")
    packet = await sock.recv()
    print(
        f"src={packet.source.hex(':')} dest={packet.destination.hex(':')} "
        f"ethertype={packet.ethertype:#06x} payload={packet.payload!r}"
    )


if __name__ == "__main__":
    asyncio.run(main())
