#![no_std]
#![no_main]
//! One TLS 1.3 client per connection. Only the broker owns sockets.
extern crate alloc;
use alloc::{string::String, sync::Arc, vec};
use core::time::Duration;
use rustls::{
    client::UnbufferedClientConnection, pki_types::UnixTime, time_provider::TimeProvider,
    unbuffered::ConnectionState as State, ClientConfig, RootCertStore,
};
use zeroize::Zeroizing;

#[global_allocator]
static ALLOC: linked_list_allocator::LockedHeap = linked_list_allocator::LockedHeap::empty();
static mut HEAP: [u8; 1024 * 1024] = [0; 1024 * 1024];
#[derive(Debug)]
struct Clock(u64);
impl TimeProvider for Clock {
    fn current_time(&self) -> Option<UnixTime> {
        Some(UnixTime::since_unix_epoch(Duration::from_secs(self.0)))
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
    fn write(&self, op: usize, bytes: &[u8]) {
        for chunk in bytes.chunks(4096) {
            // SAFETY: mailbox is a separate private writable page.
            unsafe {
                core::ptr::copy_nonoverlapping(chunk.as_ptr(), self.0 as *mut u8, chunk.len())
            }
            if self.exchange(op, chunk.len()) != chunk.len() {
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
        n
    }
}

fn run(args: &[u8], io: Channel) -> Result<(), usize> {
    let epoch = u64::from_le_bytes(args[..8].try_into().unwrap());
    let (host, request) = args[9..].split_at_checked(args[8] as usize).ok_or(3usize)?;
    let host = String::from(core::str::from_utf8(host).map_err(|_| 3usize)?);
    let trust = RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let mut config = ClientConfig::builder_with_details(
        Arc::new(rustls_rustcrypto::provider()),
        Arc::new(Clock(epoch)),
    )
    .with_protocol_versions(&[&rustls::version::TLS13])
    .map_err(|_| 3usize)?
    .with_root_certificates(trust)
    .with_no_client_auth();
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
                tx.done();
                queued = 0;
            }
            State::BlockedHandshake => read = true,
            State::WriteTraffic(mut w) => {
                if !sent {
                    let n = w.encrypt(request, &mut output).map_err(|_| 3usize)?;
                    io.write(10, &output[..n]);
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
            used -= discard
        }
        if read {
            used += io.read(&mut input[used..])
        }
    }
}
#[no_mangle]
#[link_section = ".text._start"]
pub extern "C" fn _start(ptr: usize, len: usize) -> ! {
    if !(10..=4096).contains(&len) {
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
    exit(run(args, Channel(ptr - 4096)).err().unwrap_or(0))
}
