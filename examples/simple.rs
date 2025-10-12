use pnet::packet::Packet;
use pnet::packet::ethernet::EthernetPacket;
use rawsocket_rs::server::RawServer;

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
async fn main() {
    let mut server = RawServer::new("wlp59s0").expect("Failed to create server");
    println!("Server started, waiting for packets...");
    server.spin(packet_handler).await;
}
