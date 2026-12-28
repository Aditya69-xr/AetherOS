"""Regenerate local-only revocation test fixtures with cryptography 50.0.2.

Creates new test keys in memory. Only the four public DER objects are saved.
Do not add any test authority to the live trust store.
"""
from datetime import datetime, timezone
from pathlib import Path
from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec

root = Path(__file__).resolve().parents[1] / 'crates/gx-tls/fixtures'
key = ec.generate_private_key(ec.SECP256R1())
ca = x509.Name([x509.NameAttribute(x509.NameOID.COMMON_NAME, "Aether offline revocation CA")])
host = 'revocation.invalid'


def jan(year):
    return datetime(year, 1, 1, tzinfo=timezone.utc)


def save(name, builder):
    obj = builder.sign(key, hashes.SHA256())
    (root / (name + '.der')).write_bytes(obj.public_bytes(serialization.Encoding.DER))


base = (x509.CertificateBuilder().issuer_name(ca)
        .not_valid_before(jan(2024)).not_valid_after(jan(2030)))
save('crl-root', base.subject_name(ca).serial_number(1).public_key(key.public_key())
     .add_extension(x509.BasicConstraints(ca=True, path_length=0), critical=True)
     .add_extension(x509.KeyUsage(False, False, False, False, False, True, True, False, False), critical=True))
save('crl-leaf', base.subject_name(x509.Name([x509.NameAttribute(x509.NameOID.COMMON_NAME, host)]))
     .serial_number(2).public_key(ec.generate_private_key(ec.SECP256R1()).public_key())
     .add_extension(x509.SubjectAlternativeName([x509.DNSName(host)]), critical=False)
     .add_extension(x509.BasicConstraints(ca=False, path_length=None), critical=True)
     .add_extension(x509.ExtendedKeyUsage([x509.ExtendedKeyUsageOID.SERVER_AUTH]), critical=False))
crl = (x509.CertificateRevocationListBuilder().issuer_name(ca)
       .last_update(jan(2025)).next_update(jan(2027))
       .add_extension(x509.AuthorityKeyIdentifier.from_issuer_public_key(key.public_key()), False))
save('crl-valid', crl.add_extension(x509.CRLNumber(1), False))
entry = x509.RevokedCertificateBuilder().serial_number(2).revocation_date(jan(2025)).build()
save('crl-revoked', crl.add_extension(x509.CRLNumber(2), False).add_revoked_certificate(entry))
