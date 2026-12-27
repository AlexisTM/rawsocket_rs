use pnet::datalink::{self, Channel, Config, DataLinkReceiver, DataLinkSender};
use pnet::packet::ethernet::{EtherType, MutableEthernetPacket};
use pnet::util::MacAddr;
use std::io;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, mpsc};

const HEADER_LEN: usize = MutableEthernetPacket::minimum_packet_size();
// pnet defaults to 4096, which truncates jumbo and GRO-merged frames.
const BUFFER_SIZE: usize = 65536 + HEADER_LEN;
const QUEUE_LEN: usize = 1024;
// How long the reader thread can outlive a dropped socket.
const READ_TIMEOUT: Duration = Duration::from_millis(100);

/// Raw Ethernet socket. `send` and `recv` can run concurrently.
pub struct RawSocket {
    source: MacAddr,
    sender: Arc<Mutex<Box<dyn DataLinkSender>>>,
    frames: Mutex<mpsc::Receiver<io::Result<Vec<u8>>>>,
}

impl RawSocket {
    pub fn new(interface_name: &str) -> io::Result<Self> {
        let interface = datalink::interfaces()
            .into_iter()
            .find(|iface| iface.name == interface_name)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("Interface '{interface_name}' not found"),
                )
            })?;

        let config = Config {
            read_buffer_size: BUFFER_SIZE,
            write_buffer_size: BUFFER_SIZE,
            read_timeout: Some(READ_TIMEOUT),
            ..Default::default()
        };
        match datalink::channel(&interface, config)? {
            Channel::Ethernet(tx, rx) => {
                Self::from_channel(interface.mac.unwrap_or_default(), tx, rx)
            }
            _ => Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Unsupported channel type",
            )),
        }
    }

    fn from_channel(
        source: MacAddr,
        sender: Box<dyn DataLinkSender>,
        receiver: Box<dyn DataLinkReceiver>,
    ) -> io::Result<Self> {
        let (tx, frames) = mpsc::channel(QUEUE_LEN);
        std::thread::Builder::new()
            .name("rawsocket-recv".to_string())
            .spawn(move || read_loop(receiver, tx))?;
        Ok(Self {
            source,
            sender: Arc::new(Mutex::new(sender)),
            frames: Mutex::new(frames),
        })
    }

    pub async fn send(
        &self,
        dest: MacAddr,
        ethertype: EtherType,
        payload: &[u8],
    ) -> io::Result<()> {
        let mut frame = vec![0u8; HEADER_LEN + payload.len()];
        let mut packet = MutableEthernetPacket::new(&mut frame).expect("frame fits a header");
        packet.set_destination(dest);
        packet.set_source(self.source);
        packet.set_ethertype(ethertype);
        packet.set_payload(payload);

        let mut sender = self.sender.clone().lock_owned().await;
        tokio::task::spawn_blocking(move || sender.send_to(&frame, None))
            .await
            .map_err(io::Error::other)?
            .unwrap_or_else(|| Err(io::Error::other("Frame does not fit the send buffer")))
    }

    /// Returns the next frame. Cancelling this does not lose frames.
    pub async fn recv(&self) -> io::Result<Vec<u8>> {
        self.frames
            .lock()
            .await
            .recv()
            .await
            .unwrap_or_else(|| Err(io::ErrorKind::BrokenPipe.into()))
    }
}

fn read_loop(mut receiver: Box<dyn DataLinkReceiver>, tx: mpsc::Sender<io::Result<Vec<u8>>>) {
    use io::ErrorKind::{Interrupted, TimedOut, WouldBlock};

    while !tx.is_closed() {
        let frame = match receiver.next() {
            Ok(frame) => Ok(frame.to_vec()),
            Err(e) if matches!(e.kind(), Interrupted | TimedOut | WouldBlock) => continue,
            Err(e) => Err(e),
        };
        if tx.blocking_send(frame).is_err() {
            break;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use pnet::datalink::NetworkInterface;
    use std::sync::mpsc as std_mpsc;
    use tokio::time::timeout;

    const SOURCE: MacAddr = MacAddr(2, 0, 0, 0, 0, 1);
    const SHORT: Duration = Duration::from_millis(50);
    const LONG: Duration = Duration::from_secs(5);

    struct MockSender(std_mpsc::Sender<Vec<u8>>);

    impl DataLinkSender for MockSender {
        fn build_and_send(
            &mut self,
            _: usize,
            _: usize,
            _: &mut dyn FnMut(&mut [u8]),
        ) -> Option<io::Result<()>> {
            None
        }

        fn send_to(&mut self, frame: &[u8], _: Option<NetworkInterface>) -> Option<io::Result<()>> {
            Some(self.0.send(frame.to_vec()).map_err(io::Error::other))
        }
    }

    struct MockReceiver(std_mpsc::Receiver<io::Result<Vec<u8>>>, Vec<u8>);

    impl DataLinkReceiver for MockReceiver {
        fn next(&mut self) -> io::Result<&[u8]> {
            self.1 = self
                .0
                .recv_timeout(Duration::from_millis(5))
                .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))??;
            Ok(&self.1)
        }
    }

    pub(crate) type Wire = (
        RawSocket,
        std_mpsc::Receiver<Vec<u8>>,
        std_mpsc::Sender<io::Result<Vec<u8>>>,
    );

    pub(crate) fn mock() -> Wire {
        let (sent_tx, sent) = std_mpsc::channel();
        let (inject, inject_rx) = std_mpsc::channel();
        let socket = RawSocket::from_channel(
            SOURCE,
            Box::new(MockSender(sent_tx)),
            Box::new(MockReceiver(inject_rx, Vec::new())),
        )
        .unwrap();
        (socket, sent, inject)
    }

    #[tokio::test]
    async fn send_completes_while_recv_is_pending() {
        let (socket, sent, _inject) = mock();
        tokio::select! {
            biased;
            _ = socket.recv() => panic!("nothing was injected"),
            r = timeout(LONG, socket.send(MacAddr::broadcast(), EtherType(0x88B5), b"hi")) => {
                r.unwrap().unwrap()
            }
        }
        assert_eq!(
            sent.try_recv().unwrap(),
            b"\xff\xff\xff\xff\xff\xff\x02\0\0\0\0\x01\x88\xb5hi"
        );
    }

    #[tokio::test]
    async fn cancelled_recv_does_not_lose_the_next_frame() {
        let (socket, _sent, inject) = mock();
        assert!(timeout(SHORT, socket.recv()).await.is_err());
        inject.send(Ok(vec![7; 60])).unwrap();
        let frame = timeout(LONG, socket.recv()).await.unwrap().unwrap();
        assert_eq!(frame, vec![7; 60]);
    }

    #[tokio::test]
    async fn recv_reports_errors_then_continues() {
        let (socket, _sent, inject) = mock();
        inject.send(Err(io::Error::other("link down"))).unwrap();
        inject.send(Ok(vec![1; 14])).unwrap();
        let err = timeout(LONG, socket.recv()).await.unwrap().unwrap_err();
        assert_eq!(err.to_string(), "link down");
        assert!(timeout(LONG, socket.recv()).await.unwrap().is_ok());
    }

    #[tokio::test]
    async fn dropping_the_socket_stops_the_reader() {
        let (socket, _sent, inject) = mock();
        drop(socket);
        timeout(LONG, async {
            while inject.send(Ok(vec![])).is_ok() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("reader thread still running");
    }

    #[test]
    fn unknown_interface_is_not_found() {
        let err = RawSocket::new("does-not-exist0").err().unwrap();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
    }
}
