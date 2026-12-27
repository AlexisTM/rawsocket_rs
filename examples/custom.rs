#![allow(unexpected_cfgs)]
use pnet::packet::Packet;
use pnet::packet::ethernet::{EtherType, EthernetPacket};
use rawsocket::server::RawServer;

use pnet_macros::packet;

#[packet]
pub struct Custom {
    pub message_type: u8,
    #[payload]
    pub payload: Vec<u8>,
}

// Define the custom EtherType. 0x88B5 and 0x88B6 are for local experimental use.
const CUSTOM_ETHERTYPE: EtherType = EtherType(0x88B5);

async fn packet_handler(packet_data: Vec<u8>) {
    if let Some(ethernet_packet) = EthernetPacket::new(&packet_data) {
        match ethernet_packet.get_ethertype() {
            CUSTOM_ETHERTYPE => {
                if let Some(custom_packet) = CustomPacket::new(ethernet_packet.payload()) {
                    println!(
                        "Received CUSTOM packet -> Type: {}, Payload: \"{}\"",
                        custom_packet.get_message_type(),
                        String::from_utf8_lossy(custom_packet.payload())
                    );
                } else {
                    eprintln!(
                        "Received a packet with custom EtherType, but failed to parse its payload."
                    );
                }
            }
            _ => {
                println!(
                    "Received ETHERNET packet -> From: {}, To: {}, Type: {}",
                    ethernet_packet.get_source(),
                    ethernet_packet.get_destination(),
                    ethernet_packet.get_ethertype()
                );
            }
        }
    } else {
        eprintln!("Failed to parse received bytes as an Ethernet packet.");
    }
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let interface = std::env::args().nth(1).expect("usage: <interface>");
    let mut server = RawServer::new(&interface)?;
    println!("Server started, waiting for packets...");
    server.spin(packet_handler).await
}
