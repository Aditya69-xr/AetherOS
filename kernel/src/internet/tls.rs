use super::{http, Result};
use alloc::{sync::Arc, vec, vec::Vec};
use rustls::{
    client::UnbufferedClientConnection, pki_types::UnixTime, time_provider::TimeProvider,
    unbuffered::ConnectionState as State, ClientConfig, RootCertStore,
};
use smoltcp::socket::tcp;
use zeroize::{Zeroize, Zeroizing};

#[derive(Debug)]
struct Clock;
impl TimeProvider for Clock {
    fn current_time(&self) -> Option<UnixTime> {
        let packed = crate::arch::x86_64::rtc::read()?;
        http::epoch(packed).map(|t| UnixTime::since_unix_epoch(core::time::Duration::from_secs(t)))
    }
}

pub struct Session {
    conn: UnbufferedClientConnection,
    input: Vec<u8>,
    used: usize,
    output: Vec<u8>,
    queued: usize,
    sent: usize,
    request: Option<Zeroizing<alloc::string::String>>,
    pub response: Vec<u8>,
}
impl Session {
    pub fn new(host: &str, request: alloc::string::String) -> Result<Self> {
        Clock.current_time().ok_or("CLOCK")?;
        let trust = RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let mut config = ClientConfig::builder_with_details(
            Arc::new(rustls_rustcrypto::provider()),
            Arc::new(Clock),
        )
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|_| "VERSION")?
        .with_root_certificates(trust)
        .with_no_client_auth();
        config.resumption = rustls::client::Resumption::disabled();
        let conn = UnbufferedClientConnection::new(
            Arc::new(config),
            alloc::string::String::from(host)
                .try_into()
                .map_err(|_| "NAME")?,
        )
        .map_err(|_| "CLIENT")?;
        Ok(Self {
            conn,
            input: vec![0; 65536],
            output: vec![0; 32768],
            used: 0,
            queued: 0,
            sent: 0,
            request: Some(Zeroizing::new(request)),
            response: Vec::with_capacity(32600),
        })
    }
    pub fn poll(&mut self, s: &mut tcp::Socket<'_>) -> Result<bool> {
        if s.can_recv() && self.used < self.input.len() {
            self.used += s
                .recv_slice(&mut self.input[self.used..])
                .map_err(|_| "RECV")?;
        }
        for _ in 0..24 {
            let st = self.conn.process_tls_records(&mut self.input[..self.used]);
            let mut discard = st.discard;
            let mut wait = false;
            match st.state.map_err(|e| match e {
                rustls::Error::InvalidCertificate(_) => "CERT",
                rustls::Error::PeerIncompatible(_) => "INCOMPATIBLE",
                rustls::Error::AlertReceived(_) => "ALERT",
                _ => "HANDSHAKE",
            })? {
                State::EncodeTlsData(mut encoder) => {
                    self.queued += encoder
                        .encode(&mut self.output[self.queued..])
                        .map_err(|_| "ENCODE")?
                }
                State::TransmitTlsData(tx) => {
                    if s.can_send() {
                        self.sent += s
                            .send_slice(&self.output[self.sent..self.queued])
                            .map_err(|_| "SEND")?;
                    }
                    if self.sent == self.queued {
                        tx.done();
                        self.sent = 0;
                        self.queued = 0;
                    } else {
                        wait = true
                    }
                }
                State::BlockedHandshake => wait = true,
                State::WriteTraffic(mut w) => {
                    if let Some(req) = self.request.take() {
                        self.queued = w
                            .encrypt(req.as_bytes(), &mut self.output)
                            .map_err(|_| "ENCRYPT")?;
                    }
                    if self.queued > 0 && s.can_send() {
                        self.sent += s
                            .send_slice(&self.output[self.sent..self.queued])
                            .map_err(|_| "WRITE")?;
                        if self.sent == self.queued {
                            self.queued = 0;
                            self.sent = 0;
                        }
                    }
                    wait = true;
                }
                State::ReadTraffic(mut r) => {
                    while let Some(part) = r.next_record() {
                        let part = part.map_err(|_| "RECORD")?;
                        discard += part.discard;
                        if self.response.len() + part.payload.len() > 32600 {
                            return Err("LIMIT");
                        }
                        self.response.extend_from_slice(part.payload);
                    }
                }
                State::PeerClosed | State::Closed => return Ok(true),
                _ => return Err("STATE"),
            }
            if discard > self.used {
                return Err("BUFFER");
            }
            if discard != 0 {
                self.input.copy_within(discard..self.used, 0);
                self.used -= discard;
            }
            if wait {
                break;
            }
        }
        if self.used == self.input.len() {
            return Err("RECORD_LIMIT");
        }
        Ok(false)
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.input.zeroize();
        self.output.zeroize();
        self.response.zeroize();
    }
}
