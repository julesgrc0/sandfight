use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;

use sf_net::{Backend, BackendCommand, BackendEvent, NativeBackend};
use sf_signal::{ServerConfig, serve};
use tokio::net::TcpListener;

pub struct Watched {
    inner: NativeBackend,
    registered: Arc<AtomicBool>,
}

impl Watched {
    pub fn spawn() -> Watched {
        Watched {
            inner: NativeBackend::spawn(),
            registered: Arc::default(),
        }
    }

    pub fn registered(&self) -> Arc<AtomicBool> {
        self.registered.clone()
    }
}

impl Backend for Watched {
    fn execute(&mut self, command: BackendCommand) {
        self.inner.execute(command);
    }

    fn poll(&mut self, out: &mut Vec<BackendEvent>) {
        let start = out.len();
        self.inner.poll(out);
        let opened = out[start..]
            .iter()
            .any(|event| matches!(event, BackendEvent::SocketText(text) if text.contains("OPEN")));
        if opened {
            self.registered.store(true, Ordering::Relaxed);
        }
    }

    fn now_ms(&self) -> u64 {
        self.inner.now_ms()
    }
}

pub fn start_signal() -> u16 {
    let (port_tx, port_rx) = mpsc::channel();
    thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("runtime");
        runtime.block_on(async move {
            let address: SocketAddr = "127.0.0.1:0".parse().expect("address");
            let listener = TcpListener::bind(address).await.expect("bind");
            port_tx
                .send(listener.local_addr().expect("local address").port())
                .expect("port");
            let _ = serve(listener, ServerConfig::default()).await;
        });
    });
    port_rx.recv().expect("signal port")
}
