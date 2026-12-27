use pnet::packet::Packet;
use pnet::packet::ethernet::EthernetPacket;
use rawsocket::server::RawServer;

async fn packet_handler(packet_data: Vec<u8>) {
    if let Some(packet) = EthernetPacket::new(&packet_data) {
        println!(
            "Received packet from {} to {}: {:?}",
            packet.get_source(),
            packet.get_destination(),
            String::from_utf8_lossy(packet.payload())
        );
    }
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let interface = std::env::args().nth(1).expect("usage: <interface>");
    let mut server = RawServer::new(&interface)?;
    println!("Server started, waiting for packets...");
    server.spin(packet_handler).await
}
