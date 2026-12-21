//! UDP LAN discovery: a sender announces a 4-digit PIN, receivers find it.
//!
//! The sender broadcasts a compact binary packet (PIN, HTTP port, payload
//! kind, file name, URL token, and SHA-256) to the multicast group. Receivers
//! listen on the shared port, filter packets by PIN, and learn everything they
//! need to build the download URL and verify the payload afterwards.
//!
//! Sender and receiver use *different* sockets: the sender sends from an
//! ephemeral port, the receiver listens on [`DISCOVERY_PORT`]. That keeps the
//! design robust even when both roles run on the same machine for testing.

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::time::{Duration, Instant};

use rand::Rng;

use crate::error::{Error, Result};

/// Multicast group used for sender announcements.
pub const MULTICAST_GROUP: Ipv4Addr = Ipv4Addr::new(239, 74, 111, 1);
/// UDP port receivers listen on for discovery packets.
pub const DISCOVERY_PORT: u16 = 49019;
/// Wire format version so future changes can stay compatible.
const PROTO_VERSION: u8 = 1;

/// Payload announced by the sender and matched by the receiver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Announcement {
    pub pin: u16,
    /// TCP port the sender's HTTP server listens on.
    pub http_port: u16,
    /// "file", "folder", or "text".
    pub kind: String,
    /// Advisory filename the receiver should save the payload as.
    pub file_name: String,
    /// Access token required by the sender's HTTP server.
    pub token: String,
    /// SHA-256 hex digest of the payload.
    pub checksum: String,
}

impl Announcement {
    /// Serialize into a length-prefixed binary packet.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(256);
        out.push(PROTO_VERSION);
        out.extend_from_slice(&self.pin.to_be_bytes());
        out.extend_from_slice(&self.http_port.to_be_bytes());
        push_str(&mut out, &self.kind);
        push_str(&mut out, &self.file_name);
        push_str(&mut out, &self.token);
        push_str(&mut out, &self.checksum);
        out
    }

    /// Parse a packet, rejecting malformed or foreign-version datagrams.
    pub fn decode(data: &[u8]) -> Option<Self> {
        if data.first() != Some(&PROTO_VERSION) || data.len() < 1 + 2 + 2 {
            return None;
        }
        let mut cursor = 1;
        let pin = u16::from_be_bytes([data[cursor], data[cursor + 1]]);
        cursor += 2;
        let http_port = u16::from_be_bytes([data[cursor], data[cursor + 1]]);
        cursor += 2;
        let kind = read_str(data, &mut cursor)?;
        let file_name = read_str(data, &mut cursor)?;
        let token = read_str(data, &mut cursor)?;
        let checksum = read_str(data, &mut cursor)?;
        Some(Announcement {
            pin,
            http_port,
            kind,
            file_name,
            token,
            checksum,
        })
    }
}

/// Append a length-prefixed UTF-8 string (max 255 bytes).
fn push_str(out: &mut Vec<u8>, value: &str) {
    let bytes = value.as_bytes();
    let len = bytes.len().min(255);
    out.push(len as u8);
    out.extend_from_slice(&bytes[..len]);
}

/// Read a length-prefixed UTF-8 string, advancing `cursor`.
fn read_str(data: &[u8], cursor: &mut usize) -> Option<String> {
    let len = *data.get(*cursor)? as usize;
    *cursor += 1;
    let end = cursor.checked_add(len)?;
    let slice = data.get(*cursor..end)?;
    *cursor = end;
    String::from_utf8(slice.to_vec()).ok()
}

/// Sending half: broadcasts announcements from an ephemeral UDP port.
pub struct Announcer {
    socket: UdpSocket,
}

impl Announcer {
    /// Bind an ephemeral UDP socket and enable broadcast.
    pub fn bind() -> Result<Self> {
        let socket = UdpSocket::bind(("0.0.0.0", 0))?;
        socket.set_broadcast(true)?;
        Ok(Announcer { socket })
    }

    /// Send one announcement to the multicast group and the broadcast address.
    fn send_once(&self, packet: &[u8], interval: Duration) -> Duration {
        let multicast = SocketAddrV4::new(MULTICAST_GROUP, DISCOVERY_PORT);
        let _ = self.socket.send_to(packet, multicast);
        let broadcast = SocketAddrV4::new(Ipv4Addr::BROADCAST, DISCOVERY_PORT);
        let _ = self.socket.send_to(packet, broadcast);
        interval
    }

    /// Announce `announcement` every `interval` until `deadline` elapses.
    pub fn announce_until(
        &self,
        announcement: &Announcement,
        interval: Duration,
        deadline: Instant,
    ) {
        let packet = announcement.encode();
        let mut next_send = Instant::now();
        while Instant::now() < deadline {
            if Instant::now() >= next_send {
                next_send += self.send_once(&packet, interval);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// Receiving half: listens on the shared discovery port.
pub struct Listener {
    socket: UdpSocket,
}

impl Listener {
    /// Bind [`DISCOVERY_PORT`] and join the multicast group.
    pub fn bind() -> Result<Self> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, DISCOVERY_PORT))?;
        socket.set_read_timeout(Some(Duration::from_millis(500)))?;
        let _ = socket.join_multicast_v4(&MULTICAST_GROUP, &Ipv4Addr::UNSPECIFIED);
        Ok(Listener { socket })
    }

    /// Poll for an announcement matching `pin` until `deadline`.
    pub fn wait_for(&self, pin: u16, deadline: Instant) -> Result<(Announcement, SocketAddr)> {
        let mut buffer = [0u8; 1024];
        loop {
            if Instant::now() >= deadline {
                return Err(Error::msg(format!(
                    "no sender with PIN {pin:04} found within the timeout"
                )));
            }
            match self.socket.recv_from(&mut buffer) {
                Ok((read, source)) => {
                    if let Some(announcement) = Announcement::decode(&buffer[..read]) {
                        if announcement.pin == pin {
                            return Ok((announcement, source));
                        }
                    }
                }
                Err(err)
                    if err.kind() == std::io::ErrorKind::WouldBlock
                        || err.kind() == std::io::ErrorKind::TimedOut =>
                {
                    continue;
                }
                Err(err) => return Err(Error::Io(err)),
            }
        }
    }
}

/// Generate a 4-digit PIN in the 1000-9999 range.
pub fn generate_pin() -> u16 {
    let mut rng = rand::thread_rng();
    rng.gen_range(1000..10000)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto;

    fn sample() -> Announcement {
        Announcement {
            pin: 4321,
            http_port: 8080,
            kind: "file".into(),
            file_name: "report final.pdf".into(),
            token: "AbC123xyZ".into(),
            checksum: crypto::sha256_hex(b"payload"),
        }
    }

    #[test]
    fn announcement_roundtrip() {
        let original = sample();
        let decoded = Announcement::decode(&original.encode()).expect("roundtrip should succeed");
        assert_eq!(decoded, original);
    }

    #[test]
    fn decode_rejects_garbage() {
        assert!(Announcement::decode(b"").is_none());
        assert!(Announcement::decode(&[9, 0, 1]).is_none());
        assert!(Announcement::decode(&[1, 0, 1]).is_none());
    }

    #[test]
    fn pin_is_four_digits() {
        let pin = generate_pin();
        assert!((1000..10000).contains(&pin));
    }
}
