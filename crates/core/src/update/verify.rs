use anyhow::{Context, Result, anyhow};
use ed25519_dalek::{Signature, VerifyingKey};

fn unhex<const N: usize>(s: &str) -> Result<[u8; N]> {
    let s = s.trim();
    if s.len() != N * 2 || !s.is_ascii() {
        return Err(anyhow!("expected {} hex chars, got {}", N * 2, s.len()));
    }
    let mut out = [0u8; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).context("hex")?;
    }
    Ok(out)
}

/// Checks `data` against a hex signature made by the key `public_hex`.
pub fn verify(public_hex: &str, sig_hex: &str, data: &[u8]) -> Result<()> {
    let key = VerifyingKey::from_bytes(&unhex(public_hex)?).context("public key")?;
    let sig = Signature::from_bytes(&unhex(sig_hex).context("signature")?);
    key.verify_strict(data, &sig)
        .map_err(|_| anyhow!("update signature does not match, refusing to install"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }

    #[test]
    fn accepts_good_rejects_tampered() {
        let sk = SigningKey::from_bytes(&[7u8; 32]);
        let pk = hex(sk.verifying_key().as_bytes());
        let sig = hex(&sk.sign(b"payload").to_bytes());
        assert!(verify(&pk, &sig, b"payload").is_ok());
        assert!(verify(&pk, &sig, b"payloae").is_err());
        assert!(verify(&pk, "zz", b"payload").is_err());
    }

    #[test]
    fn release_workflow_signature_verifies_with_the_embedded_key() {
        let sig = include_str!("fixtures/payload.sig");
        let data = include_bytes!("fixtures/payload.txt");
        verify(crate::update::PUBLIC_KEY_HEX, sig, data).unwrap();
    }
}
