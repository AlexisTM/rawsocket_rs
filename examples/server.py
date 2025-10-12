#!/usr/bin/env python
import asyncio
from rawsocket import RawSocket, list_interfaces


async def main():
    devices = list_interfaces()
    device = None
    for dev in devices:
        if "192.168.178.66/24" in dev.ips:
            device = dev
    print(device)
    try:
        # Replace "wlp59s0" with your network interface
        sock = RawSocket(device.name)
        print("Socket created successfully!")
        dest_mac = b"\xff\xff\xff\xff\xff\xff"  # Broadcast
        ethertype = 0x0800  # IPv4
        payload = b"Hello from asyncio!"
        print("Sending packet...")
        await sock.send(dest_mac, ethertype, payload)
        print("Packet sent!")
        print("Receiving packet...")
        packet = await sock.recv()
        print(
            f"Received packet: src={packet.source}, dest={packet.destination}, ethertype={packet.ethertype}"
        )
        print(f"Payload: {packet.payload.decode(errors='ignore')}")
    except Exception as e:
        print(f"An error occurred: {e}")


if __name__ == "__main__":
    asyncio.run(main())
