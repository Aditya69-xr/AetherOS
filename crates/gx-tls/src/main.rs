#![no_std]
#![no_main]
//! One TLS 1.3 client per connection. Only the broker owns sockets.
extern crate alloc;
mod request;
use alloc::{sync::Arc, vec};
use core::time::Duration;
use rustls::{
    client::UnbufferedClientConnection, pki_types::UnixTime, time_provider::TimeProvider,
    unbuffered::ConnectionState as State, ClientConfig, RootCertStore,
};
use zeroize::{Zeroize, Zeroizing};

#[global_allocator]
static ALLOC: linked_list_allocator::LockedHeap = linked_list_allocator::LockedHeap::empty();
static mut HEAP: [u8; 1024 * 1024] = [0; 1024 * 1024];
#[derive(Debug)]
struct Clock;
impl TimeProvider for Clock {
    fn current_time(&self) -> Option<UnixTime> {
        // Obtain time at verification, including after a delayed handshake.
        let now: usize;
        // SAFETY: the TLS-only operation accepts no pointers or payloads.
        unsafe { core::arch::asm!("int 0x80", inout("rax") 21usize=>now, in("rdi") 0usize) }
        (now != 0).then(|| UnixTime::since_unix_epoch(Duration::from_secs(now as u64)))
    }
}
fn exit(code: usize) -> ! {
    // SAFETY: integer-only termination service.
    unsafe { core::arch::asm!("int 0x80",in("rax") 1usize,in("rdi") code,options(noreturn)) }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    exit(3)
}

struct Channel(usize);
impl Channel {
    fn exchange(&self, op: usize, count: usize) -> usize {
        let result: usize;
        // SAFETY: kernel restricts all transfers to the single mapped page.
        unsafe { core::arch::asm!("int 0x80",inout("rax") op=>result,in("rdi") count) }
        result
    }
    fn clear(&self, len: usize) {
        // SAFETY: the worker owns this private page between synchronous traps.
        if len > 4096 {
            exit(4)
        }
        unsafe { core::slice::from_raw_parts_mut(self.0 as *mut u8, len) }.zeroize();
    }
    fn write(&self, op: usize, bytes: &[u8]) {
        for chunk in bytes.chunks(4096) {
            // SAFETY: mailbox is a separate private writable page.
            unsafe {
                core::ptr::copy_nonoverlapping(chunk.as_ptr(), self.0 as *mut u8, chunk.len())
            }
            let written = self.exchange(op, chunk.len());
            self.clear(chunk.len());
            if written != chunk.len() {
                exit(4)
            }
        }
    }
    fn read(&self, buf: &mut [u8]) -> usize {
        let limit = buf.len().min(4096);
        if limit == 0 {
            exit(4)
        }
        let n = self.exchange(9, limit);
        if n == 0 || n > limit {
            exit(4)
        }
        // SAFETY: result fits mailbox and destination. No shared borrow across traps.
        unsafe { core::ptr::copy_nonoverlapping(self.0 as *const u8, buf.as_mut_ptr(), n) }
        self.clear(n);
        n
    }
}

mod selftest;
fn public_roots() -> RootCertStore {
    RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned())
}
fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    let mut provider = rustls::crypto::ring::default_provider();
    // Keep the provider's complete group set. Prefer the X25519 share to
    // avoid an extra round trip with the tested resolvers and origins.
    if let Some(index) = provider
        .kx_groups
        .iter()
        .position(|g| g.name() == rustls::NamedGroup::X25519)
    {
        provider.kx_groups[..=index].rotate_right(1);
    }
    Arc::new(provider)
}
fn run(args: &[u8], io: Channel) -> Result<(), usize> {
    let url = core::str::from_utf8(&args[1..]).map_err(|_| 3usize)?;
    let site = request::Site::parse(url).ok_or(3usize)?;
    let endpoint = match args[0] {
        0 => site,
        1 => site.dns(false),
        2 => site.dns(true),
        _ => return Err(3),
    };
    let request = Zeroizing::new(endpoint.request());
    let host = endpoint.host;
    let trust = public_roots();
    let mut config = ClientConfig::builder_with_details(provider(), Arc::new(Clock))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|_| 3usize)?
        .with_root_certificates(trust)
        .with_no_client_auth();
    // Only the HTTP/1.1 parser is present. Never advertise HTTP/2 or early data.
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    config.enable_early_data = false;
    config.resumption = rustls::client::Resumption::disabled();
    let mut conn =
        UnbufferedClientConnection::new(Arc::new(config), host.try_into().map_err(|_| 3usize)?)
            .map_err(|_| 3usize)?;
    let mut input = Zeroizing::new(vec![0; 65536]);
    let mut output = Zeroizing::new(vec![0; 32768]);
    let (mut used, mut queued, mut sent) = (0, 0, false);
    loop {
        let st = conn.process_tls_records(&mut input[..used]);
        let mut discard = st.discard;
        let mut read = false;
        match st.state.map_err(|err| match err {
            rustls::Error::InvalidCertificate(_) => 2usize,
            _ => 3usize,
        })? {
            State::EncodeTlsData(mut encoder) => {
                queued += encoder.encode(&mut output[queued..]).map_err(|_| 3usize)?
            }
            State::TransmitTlsData(tx) => {
                io.write(10, &output[..queued]);
                output[..queued].zeroize();
                tx.done();
                queued = 0;
            }
            State::BlockedHandshake => read = true,
            State::WriteTraffic(mut w) => {
                if !sent {
                    let n = w
                        .encrypt(request.as_bytes(), &mut output)
                        .map_err(|_| 3usize)?;
                    io.write(10, &output[..n]);
                    output[..n].zeroize();
                    sent = true;
                }
                read = true;
            }
            State::ReadTraffic(mut r) if sent => {
                while let Some(part) = r.next_record() {
                    let part = part.map_err(|_| 3usize)?;
                    discard += part.discard;
                    io.write(11, part.payload);
                }
            }
            State::PeerClosed | State::Closed => return Ok(()),
            _ => return Err(3),
        }
        if discard > used {
            return Err(3);
        }
        if discard != 0 {
            input.copy_within(discard..used, 0);
            input[used - discard..used].zeroize();
            used -= discard
        }
        if read {
            used += io.read(&mut input[used..])
        }
    }
}
// Verify the register boundary before Rust emits its first SSE instruction.
// A worker must start clean and retain its own registers across a yield.
core::arch::global_asm!(
    r#"
.section .text._start,"ax"
.global _start
_start:
    pxor xmm1, xmm1
    pcmpeqb xmm1, xmm15
    pmovmskb eax, xmm1
    cmp eax, 65535
    jne 2f
    mov eax, 0x473853
    movd xmm15, eax
    xor eax, eax
    int 0x80
    movd eax, xmm15
    cmp eax, 0x473853
    jne 2f
    jmp tls_main
2:
    mov eax, 1
    mov edi, 4
    int 0x80
    ud2
"#
);
#[no_mangle]
pub extern "C" fn tls_main(ptr: usize, len: usize) -> ! {
    if !(2..=97).contains(&len) {
        exit(3)
    }
    // SAFETY: one entry per address space. The loader maps BSS as private RW/NX,
    // one read-only argument page and the distinct mailbox immediately below it.
    let args = unsafe {
        ALLOC
            .lock()
            .init(core::ptr::addr_of_mut!(HEAP).cast::<u8>(), 1024 * 1024);
        core::slice::from_raw_parts(ptr as *const u8, len)
    };
    // An impossible launch record, reserved for the boot check. It exits
    // without reading the socket or sending any data.
    if args == [254; 10] {
        exit(if selftest::check() { 5 } else { 4 })
    }
    exit(run(args, Channel(ptr - 4096)).err().unwrap_or(0))
}
