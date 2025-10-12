use crate::socket::RawSocket;
use pnet::packet::ethernet::EthernetPacket;

pub struct RawServer {
    socket: RawSocket,
}

impl RawServer {
    pub fn new(interface_name: &str) -> Result<Self, String> {
        let socket = RawSocket::new(interface_name)?;
        Ok(RawServer { socket })
    }

    pub async fn spin<F, Fut>(&mut self, mut callback: F)
    where
        F: FnMut(Vec<u8>) -> Fut + Send + 'static + Clone,
        Fut: std::future::Future<Output = ()> + Send + 'static,
    {
        loop {
            match self.socket.recv() {
                Ok(packet) => {
                    callback(packet);
                }
                Err(e) => {
                    eprintln!("Error receiving packet: {}", e);
                }
            }
        }
    }
}
