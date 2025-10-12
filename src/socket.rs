use pnet::datalink::{self, Channel, NetworkInterface};
use pnet::packet::Packet;
use pnet::packet::ethernet::{EtherType, MutableEthernetPacket};
use pnet::util::MacAddr;
use std::io;

pub struct RawSocket {
    interface: NetworkInterface,
    sender: Box<dyn datalink::DataLinkSender>,
    receiver: Box<dyn datalink::DataLinkReceiver>,
}

impl RawSocket {
    pub async fn new(interface_name: &str) -> Result<Self, String> {
        let interface = datalink::interfaces()
            .into_iter()
            .find(|iface| iface.name == interface_name)
            .ok_or_else(|| format!("Interface '{}' not found", interface_name))?;

        let (sender, receiver) = match datalink::channel(&interface, Default::default()) {
            Ok(Channel::Ethernet(tx, rx)) => (tx, rx),
            Ok(_) => return Err("Unsupported channel type".to_string()),
            Err(e) => return Err(format!("Failed to create channel: {}", e)),
        };

        Ok(RawSocket {
            interface,
            sender,
            receiver,
        })
    }

    pub async fn send(&mut self, dest: MacAddr, ethertype: EtherType, payload: &[u8]) -> Result<(), io::Error> {
        let mut buffer = vec![0u8; 14 + payload.len()];
        let mut packet = MutableEthernetPacket::new(&mut buffer).unwrap();

        packet.set_destination(dest);
        if let Some(mac) = self.interface.mac {
            packet.set_source(mac);
        }
        packet.set_ethertype(ethertype);
        packet.set_payload(payload);

        self.sender.send_to(packet.packet(), None).unwrap()
    }

    pub async fn recv(&mut self) -> Result<Vec<u8>, io::Error> {
        match self.receiver.next() {
            Ok(packet) => Ok(packet.to_vec()),
            Err(e) => Err(e),
        }
    }
}
