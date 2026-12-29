//! Runs before network use. The fixture CA never enters the live root store.
use super::{Arc, Duration, RootCertStore, UnixTime};
use rustls::{
    client::{danger::ServerCertVerifier, WebPkiServerVerifier},
    pki_types::CertificateDer,
};

pub fn check() -> bool {
    let groups = super::provider();
    if !groups.kx_groups.iter().map(|group| group.name()).eq([
        rustls::NamedGroup::X25519,
        rustls::NamedGroup::secp384r1,
        rustls::NamedGroup::secp256r1,
    ]) {
        return false;
    }
    // Establish the same provider policy at boot and on live connections.
    // Reject an unexpected cipher before making a public request.
    if groups.cipher_suites.is_empty()
        || !groups.cipher_suites.iter().all(|s| {
            matches!(
                s.suite(),
                rustls::CipherSuite::TLS13_AES_128_GCM_SHA256
                    | rustls::CipherSuite::TLS13_AES_256_GCM_SHA384
                    | rustls::CipherSuite::TLS13_CHACHA20_POLY1305_SHA256
            )
        })
    {
        return false;
    }
    let mut local = RootCertStore::empty();
    local
        .add(CertificateDer::from(
            &include_bytes!("../fixtures/root.der")[..],
        ))
        .unwrap();
    let leaf = CertificateDer::from(&include_bytes!("../fixtures/leaf.der")[..]);
    let make = |roots| {
        WebPkiServerVerifier::builder_with_provider(Arc::new(roots), super::provider())
            .build()
            .unwrap()
    };
    let verifier = make(local);
    let check = |verifier: &WebPkiServerVerifier, host: &'static str, time: u64| {
        verifier
            .verify_server_cert(
                &leaf,
                &[],
                &host.try_into().unwrap(),
                &[],
                UnixTime::since_unix_epoch(Duration::from_secs(time)),
            )
            .is_ok()
    };
    let valid = 1767225600;
    let host = "verify.invalid";
    let mut changed = include_bytes!("../fixtures/leaf.der").to_vec();
    let last = changed.len() - 1;
    changed[last] ^= 1;
    let invalid = [&changed[..], &changed[..last], &[][..]];
    let rejects_bad_der = invalid.into_iter().all(|der| {
        verifier
            .verify_server_cert(
                &CertificateDer::from(der),
                &[],
                &host.try_into().unwrap(),
                &[],
                UnixTime::since_unix_epoch(Duration::from_secs(valid)),
            )
            .is_err()
    });
    rejects_bad_der
        && check(&verifier, host, valid)
        && !check(&verifier, "sub.verify.invalid", valid)
        && !check(&verifier, "verify.invalid.example", valid)
        && !check(&verifier, "other.invalid", valid)
        && !check(&verifier, host, 1704067200)
        && !check(&verifier, host, 1830297600)
        && !check(&make(super::public_roots()), host, valid)
        && revocation()
        && entropy_failure()
}

fn revocation() -> bool {
    use rustls::{pki_types::CertificateRevocationListDer, CertificateError, Error};
    let mut roots = RootCertStore::empty();
    let ca = CertificateDer::from(&include_bytes!("../fixtures/crl-root.der")[..]);
    if roots.add(ca).is_err() {
        return false;
    }
    let leaf = CertificateDer::from(&include_bytes!("../fixtures/crl-leaf.der")[..]);
    let hostname = "revocation.invalid".try_into().unwrap();
    let check = |bytes: &'static [u8], time: u64| {
        let verifier =
            WebPkiServerVerifier::builder_with_provider(Arc::new(roots.clone()), super::provider())
                .with_crls([CertificateRevocationListDer::from(bytes)])
                .enforce_revocation_expiration()
                .build()
                .unwrap();
        verifier.verify_server_cert(
            &leaf,
            &[],
            &hostname,
            &[],
            UnixTime::since_unix_epoch(Duration::from_secs(time)),
        )
    };
    let good = include_bytes!("../fixtures/crl-valid.der");
    let revoked = include_bytes!("../fixtures/crl-revoked.der");
    check(good, 1767225600).is_ok()
        && matches!(
            check(revoked, 1767225600),
            Err(Error::InvalidCertificate(CertificateError::Revoked))
        )
        && matches!(
            check(good, 1830297600),
            Err(Error::InvalidCertificate(
                CertificateError::ExpiredRevocationListContext { .. }
                    | CertificateError::ExpiredRevocationList
            ))
        )
}

// Only this disposable client receives the failing source. No fallback RNG.
fn entropy_failure() -> bool {
    use rustls::{
        client::UnbufferedClientConnection,
        crypto::{GetRandomFailed, SecureRandom},
        ClientConfig,
    };
    #[derive(Debug)]
    struct Unavailable;
    impl SecureRandom for Unavailable {
        fn fill(&self, _: &mut [u8]) -> Result<(), GetRandomFailed> {
            Err(GetRandomFailed)
        }
    }
    let mut provider = (*super::provider()).clone();
    provider.secure_random = &Unavailable;
    let config = ClientConfig::builder_with_details(Arc::new(provider), Arc::new(super::Clock))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .unwrap()
        .with_root_certificates(super::public_roots())
        .with_no_client_auth();
    matches!(
        UnbufferedClientConnection::new(Arc::new(config), "verify.invalid".try_into().unwrap()),
        Err(rustls::Error::FailedToGetRandomBytes)
    )
}
