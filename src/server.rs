use crate::socket::RawSocket;
use std::io;
use tokio::task::JoinSet;

pub struct RawServer {
    socket: RawSocket,
}

impl RawServer {
    pub fn new(interface_name: &str) -> io::Result<Self> {
        Ok(Self {
            socket: RawSocket::new(interface_name)?,
        })
    }

    /// Runs `callback` on each frame, in order, until receiving fails.
    pub async fn spin<F, Fut>(&mut self, mut callback: F) -> io::Result<()>
    where
        F: FnMut(Vec<u8>) -> Fut,
        Fut: Future<Output = ()>,
    {
        loop {
            callback(self.socket.recv().await?).await;
        }
    }

    /// Like `spin`, but runs up to `limit` callbacks at once, so frames may be
    /// handled out of order. Waits for running callbacks before returning an error.
    pub async fn spin_parallel<F, Fut>(&mut self, limit: usize, mut callback: F) -> io::Result<()>
    where
        F: FnMut(Vec<u8>) -> Fut,
        Fut: Future<Output = ()> + Send + 'static,
    {
        let mut running = JoinSet::new();
        loop {
            while running.try_join_next().is_some() {}
            if running.len() >= limit.max(1) {
                running.join_next().await;
            }
            match self.socket.recv().await {
                Ok(frame) => running.spawn(callback(frame)),
                Err(e) => {
                    while running.join_next().await.is_some() {}
                    return Err(e);
                }
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::socket::tests::mock;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    use std::time::Duration;

    /// Handles 6 frames, then an error. Returns (peak concurrency, completed).
    async fn run(limit: Option<usize>) -> (usize, usize) {
        let (socket, _sent, inject) = mock();
        for _ in 0..6 {
            inject.send(Ok(vec![0; 14])).unwrap();
        }
        inject.send(Err(io::Error::other("link down"))).unwrap();

        let stats = Arc::new([const { AtomicUsize::new(0) }; 3]);
        let shared = stats.clone();
        let callback = move |_| {
            let stats = shared.clone();
            async move {
                let [active, peak, done] = &*stats;
                peak.fetch_max(active.fetch_add(1, SeqCst) + 1, SeqCst);
                tokio::time::sleep(Duration::from_millis(50)).await;
                active.fetch_sub(1, SeqCst);
                done.fetch_add(1, SeqCst);
            }
        };
        let mut server = RawServer { socket };
        let result = match limit {
            Some(limit) => server.spin_parallel(limit, callback).await,
            None => server.spin(callback).await,
        };
        assert_eq!(result.unwrap_err().to_string(), "link down");
        (stats[1].load(SeqCst), stats[2].load(SeqCst))
    }

    #[tokio::test]
    async fn spin_is_sequential() {
        assert_eq!(run(None).await, (1, 6));
    }

    #[tokio::test]
    async fn spin_parallel_respects_limit_and_finishes_callbacks() {
        assert_eq!(run(Some(3)).await, (3, 6));
    }
}
