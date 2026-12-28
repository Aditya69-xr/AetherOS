#![no_std]
//! Packet capability for the fixed VirtualBox NAT profile. No packet parsing
//! library is needed in the kernel to decide whether a frame may cross.
const GATE: [u8; 6] = [0x52, 0x54, 0, 0x12, 0x35, 0];
const LOCAL: [u8; 4] = [10, 0, 2, 15];
pub struct Flow {
    pub mac: [u8; 6],
    pub remote: [u8; 4],
    pub port: u16,
}
impl Flow {
    /// Normal teardown may submit only a bare TCP reset on the assigned flow.
    pub fn reset_only(&self, p: &[u8]) -> bool {
        p.len() == 54
            && self.permits(p, true)
            && p[12..14] == [8, 0]
            && p[46] == 0x50
            && matches!(p[47], 0x04 | 0x14)
    }
    pub fn permits(&self, p: &[u8], out: bool) -> bool {
        if !(42..=1514).contains(&p.len()) {
            return false;
        }
        let (src, dst) = if out {
            (&p[6..12], &p[..6])
        } else {
            (&p[..6], &p[6..12])
        };
        if src != self.mac {
            return false;
        }
        if p[12..14] == [8, 6] {
            return p[14..21] == [0, 1, 8, 0, 6, 4, 0]
                && if out {
                    p.len() == 42
                        && dst == [255; 6]
                        && p[21] == 1
                        && p[22..28] == self.mac
                        && p[28..32] == LOCAL
                        && p[32..38] == [255; 6]
                        && p[38..42] == [10, 0, 2, 2]
                } else {
                    dst == GATE
                        && p[21] == 2
                        && p[22..28] == GATE
                        && p[28..32] == [10, 0, 2, 2]
                        && p[32..38] == self.mac
                        && p[38..42] == LOCAL
                };
        }
        if dst != GATE
            || p.len() < 54
            || p[12..15] != [8, 0, 69]
            || p[23] != 6
            || p[20] & 0xbf != 0
            || p[21] != 0
        {
            return false;
        }
        let size = u16::from_be_bytes([p[16], p[17]]) as usize;
        let header = (p[46] >> 4) as usize * 4;
        if size + 14 > p.len() || (out && size + 14 != p.len()) || header < 20 || 20 + header > size
        {
            return false;
        }
        let (a, b, x, y) = if out {
            (26, 30, 34, 36)
        } else {
            (30, 26, 36, 34)
        };
        p[a..a + 4] == LOCAL
            && p[b..b + 4] == self.remote
            && p[x..x + 2] == self.port.to_be_bytes()
            && p[y..y + 2] == 443u16.to_be_bytes()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_flow() {
        let flow = Flow {
            mac: [82, 84, 0, 18, 52, 86],
            remote: [1; 4],
            port: 51234,
        };
        let mut f = [0u8; 54];
        f[..6].copy_from_slice(&GATE);
        f[6..12].copy_from_slice(&flow.mac);
        f[12..15].copy_from_slice(&[8, 0, 69]);
        f[17] = 40;
        f[23] = 6;
        f[46] = 80;
        f[26..30].copy_from_slice(&LOCAL);
        f[30..34].copy_from_slice(&flow.remote);
        f[34..36].copy_from_slice(&flow.port.to_be_bytes());
        f[36..38].copy_from_slice(&443u16.to_be_bytes());
        assert!(!flow.reset_only(&f));
        f[47] = 0x14;
        assert!(flow.reset_only(&f));
        let mut extended = [0u8; 55];
        extended[..54].copy_from_slice(&f);
        extended[17] = 41;
        assert!(flow.permits(&extended, true));
        assert!(!flow.reset_only(&extended));
        f[47] = 0;
        for out in [true, false] {
            assert!(flow.permits(&f, out));
            assert!(!flow.permits(&f, !out));
            for i in 0..54 {
                assert!(!flow.permits(&f[..i], out))
            }
            for i in (0..15).chain([16, 17, 20, 21, 23]).chain(26..38) {
                let mut bad = f;
                bad[i] ^= 1;
                assert!(!flow.permits(&bad, out))
            }
            for i in 0..6 {
                f.swap(i, i + 6)
            }
            for i in 26..30 {
                f.swap(i, i + 4)
            }
            for i in 34..36 {
                f.swap(i, i + 2)
            }
        }
    }
    #[test]
    fn only_gateway_discovery() {
        let flow = Flow {
            mac: [82, 84, 0, 18, 52, 86],
            remote: [1; 4],
            port: 51234,
        };
        let mut f = [255; 42];
        f[6..12].copy_from_slice(&flow.mac);
        f[12..22].copy_from_slice(&[8, 6, 0, 1, 8, 0, 6, 4, 0, 1]);
        f[22..28].copy_from_slice(&flow.mac);
        f[28..32].copy_from_slice(&LOCAL);
        f[38..].copy_from_slice(&[10, 0, 2, 2]);
        assert!(flow.permits(&f, true));
        for i in 0..42 {
            let mut bad = f;
            bad[i] ^= 1;
            assert!(!flow.permits(&bad, true))
        }
    }
}
