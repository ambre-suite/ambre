//! The handshake probe of the web front (`SRV-402`).
//!
//! The ring provider of rustls carries no ML-KEM. The probe therefore brings
//! the hybrid group `X25519MLKEM768` of its own: ML-KEM-768 of the `ml-kem`
//! crate beside X25519, as draft-ietf-tls-ecdhe-mlkem lays them out. It offers
//! that group alone. A front that completes the handshake has therefore
//! negotiated it.

use std::net::TcpStream;
use std::sync::Arc;

use ml_kem::{Decapsulate, DecapsulationKey, KeyExport, MlKem768, Seed};
use tokio_rustls::rustls;
use tokio_rustls::rustls::client::danger::{
    HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier,
};
use tokio_rustls::rustls::crypto::{
    ActiveKeyExchange, CryptoProvider, SharedSecret, SupportedKxGroup,
};
use tokio_rustls::rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use tokio_rustls::rustls::{DigitallySignedStruct, NamedGroup, SignatureScheme};

/// The bytes of the ML-KEM-768 ciphertext a server share opens with.
const MLKEM_CIPHERTEXT: usize = 1088;
/// The bytes of an X25519 public key, which closes each share.
const X25519_KEY: usize = 32;

/// The hybrid group `X25519MLKEM768`, client side.
#[derive(Debug)]
pub(super) struct X25519MlKem768;

/// The one group the probe offers.
pub(super) static HYBRID: X25519MlKem768 = X25519MlKem768;

impl SupportedKxGroup for X25519MlKem768 {
    fn start(&self) -> Result<Box<dyn ActiveKeyExchange>, rustls::Error> {
        let mut seed = [0u8; 64];
        let mut scalar = [0u8; X25519_KEY];
        getrandom::fill(&mut seed).map_err(|_| rustls::Error::FailedToGetRandomBytes)?;
        getrandom::fill(&mut scalar).map_err(|_| rustls::Error::FailedToGetRandomBytes)?;
        let kem = DecapsulationKey::<MlKem768>::from_seed(Seed::from(seed));
        let ecdh = x25519_dalek::StaticSecret::from(scalar);
        // The client share: the encapsulation key, then the X25519 key.
        let mut share = kem.encapsulation_key().to_bytes().to_vec();
        share.extend_from_slice(x25519_dalek::PublicKey::from(&ecdh).as_bytes());
        Ok(Box::new(Active { kem, ecdh, share }))
    }

    fn name(&self) -> NamedGroup {
        NamedGroup::X25519MLKEM768
    }
}

/// One exchange in flight: the two secrets of the client and its share.
struct Active {
    kem: DecapsulationKey<MlKem768>,
    ecdh: x25519_dalek::StaticSecret,
    share: Vec<u8>,
}

impl ActiveKeyExchange for Active {
    fn complete(self: Box<Self>, peer: &[u8]) -> Result<SharedSecret, rustls::Error> {
        if peer.len() != MLKEM_CIPHERTEXT + X25519_KEY {
            return Err(rustls::Error::General(format!(
                "a server share of {} bytes, not {}",
                peer.len(),
                MLKEM_CIPHERTEXT + X25519_KEY
            )));
        }
        let (ciphertext, key) = peer.split_at(MLKEM_CIPHERTEXT);
        let kem = self
            .kem
            .decapsulate_slice(ciphertext)
            .map_err(|_| rustls::Error::General("a malformed ciphertext".to_owned()))?;
        let key: [u8; X25519_KEY] = key
            .try_into()
            .map_err(|_| rustls::Error::General("a malformed X25519 key".to_owned()))?;
        let ecdh = self
            .ecdh
            .diffie_hellman(&x25519_dalek::PublicKey::from(key));
        // The secret: the ML-KEM secret, then the X25519 one.
        let mut secret = kem.to_vec();
        secret.extend_from_slice(ecdh.as_bytes());
        Ok(SharedSecret::from(secret))
    }

    fn pub_key(&self) -> &[u8] {
        &self.share
    }

    fn group(&self) -> NamedGroup {
        NamedGroup::X25519MLKEM768
    }
}

/// A verifier for a stack under test, whose certificate comes from an
/// authority of its own. It checks each signature of the handshake, and no
/// chain.
#[derive(Debug)]
struct TestStackCertificate(Arc<CryptoProvider>);

impl ServerCertVerifier for TestStackCertificate {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

/// The group a TLS 1.3 handshake with `host:port` negotiates, offering the hybrid group alone.
pub(super) fn negotiated_group(host: &str, port: u16) -> Result<NamedGroup, String> {
    let provider = Arc::new(CryptoProvider {
        kx_groups: vec![&HYBRID],
        ..rustls::crypto::ring::default_provider()
    });
    let config = rustls::ClientConfig::builder_with_provider(Arc::clone(&provider))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| e.to_string())?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(TestStackCertificate(provider)))
        .with_no_client_auth();
    let name = ServerName::try_from(host.to_owned()).map_err(|e| e.to_string())?;
    let mut tls =
        rustls::ClientConnection::new(Arc::new(config), name).map_err(|e| e.to_string())?;
    let mut socket = TcpStream::connect((host, port)).map_err(|e| e.to_string())?;
    while tls.is_handshaking() {
        tls.complete_io(&mut socket).map_err(|e| e.to_string())?;
    }
    tls.negotiated_key_exchange_group()
        .map(|group| group.name())
        .ok_or_else(|| "the handshake names no group".to_owned())
}

#[cfg(test)]
#[path = "tls_front_tests.rs"]
mod tests;
