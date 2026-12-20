//! Opaque sync cursor: the internal change sequence, AEAD-encrypted with a key that lives only
//! in server memory. Clients cannot read or compare cursors, so they cannot measure how much
//! (hidden) activity happened between two pulls. After a restart old cursors fail to decrypt
//! and the client gets a full snapshot.

use chacha20poly1305::XChaCha20Poly1305;
use chacha20poly1305::aead::{Aead, Generate, Key, KeyInit, Nonce, Payload};

const NONCE_LEN: usize = 24;

pub struct CursorCodec {
    cipher: XChaCha20Poly1305,
}

impl CursorCodec {
    /// New codec with a random key.
    pub fn new() -> CursorCodec {
        let key = Key::<XChaCha20Poly1305>::generate();
        CursorCodec {
            cipher: XChaCha20Poly1305::new(&key),
        }
    }

    /// Cursor token for `seq`, bound to `user_id` (a cursor of another user does not decrypt).
    pub fn encode(&self, user_id: &str, seq: i64) -> String {
        let nonce = Nonce::<XChaCha20Poly1305>::generate();
        let sealed = self
            .cipher
            .encrypt(
                &nonce,
                Payload {
                    msg: &(seq.max(0) as u64).to_be_bytes(),
                    aad: user_id.as_bytes(),
                },
            )
            .expect("encrypting 8 bytes cannot fail");
        let mut out = nonce.to_vec();
        out.extend_from_slice(&sealed);
        hex::encode(out)
    }

    /// `None` for anything that is not a cursor issued by this process for this user.
    pub fn decode(&self, user_id: &str, token: &str) -> Option<i64> {
        let raw = hex::decode(token.trim()).ok()?;
        if raw.len() != NONCE_LEN + 8 + 16 {
            return None;
        }
        let nonce = Nonce::<XChaCha20Poly1305>::try_from(&raw[..NONCE_LEN]).ok()?;
        let plain = self
            .cipher
            .decrypt(
                &nonce,
                Payload {
                    msg: &raw[NONCE_LEN..],
                    aad: user_id.as_bytes(),
                },
            )
            .ok()?;
        let seq = u64::from_be_bytes(plain.try_into().ok()?);
        i64::try_from(seq).ok()
    }
}

impl Default for CursorCodec {
    fn default() -> Self {
        CursorCodec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_randomised() {
        let c = CursorCodec::new();
        let a = c.encode("u1", 42);
        let b = c.encode("u1", 42);
        assert_ne!(a, b, "random nonce");
        assert_eq!(c.decode("u1", &a), Some(42));
        assert_eq!(c.decode("u1", &b), Some(42));
        assert!(a.parse::<i64>().is_err(), "not a number: {a}");
    }

    #[test]
    fn rejects_garbage_other_key_other_user_and_tampering() {
        let c = CursorCodec::new();
        let t = c.encode("u1", 7);
        assert_eq!(c.decode("u2", &t), None);
        assert_eq!(CursorCodec::new().decode("u1", &t), None);
        for bad in ["", "7", "abc", "zz", &"00".repeat(48)] {
            assert_eq!(c.decode("u1", bad), None, "{bad}");
        }
        let mut tampered = t.clone().into_bytes();
        let last = tampered.len() - 1;
        tampered[last] = if tampered[last] == b'0' { b'1' } else { b'0' };
        assert_eq!(c.decode("u1", &String::from_utf8(tampered).unwrap()), None);
    }
}
