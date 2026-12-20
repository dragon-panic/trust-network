//! Mutual TLS for one hop. A second, independently pinned server authenticates
//! the service before the first TN packet crosses the stream.
use crate::routes::Target;
use anyhow::{Result, ensure};
use crypto::{Credential, Id, Signed, Statement};
use rustls::{
    ClientConfig, RootCertStore, ServerConfig,
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use serde::{Deserialize, Serialize};

pub(super) const NAME: &str = "tn.invalid";
const HOP: &[u8] = b"tn/link/1";
const SERVICE: &[u8] = b"tn/service/1";

/// Store this only in the endpoint owner's private installation.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    certificate: Vec<u8>,
    private_key: Vec<u8>,
}

impl Identity {
    pub fn generate() -> Result<Self> {
        let key = rcgen::generate_simple_self_signed(vec![NAME.into()])?;
        Ok(Self {
            certificate: key.cert.der().to_vec(),
            private_key: key.signing_key.serialize_der(),
        })
    }

    pub fn certificate(&self) -> &[u8] {
        &self.certificate
    }

    fn chain(&self) -> Vec<CertificateDer<'static>> {
        vec![self.certificate.clone().into()]
    }
    fn key(&self) -> PrivateKeyDer<'static> {
        PrivatePkcs8KeyDer::from(self.private_key.clone()).into()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceBinding {
    pub network: Credential,
    pub destination: Id,
    pub profile: String,
    pub certificate: Vec<u8>,
    pub from: u64,
    pub until: u64,
}

impl Statement for ServiceBinding {
    const SCHEMA: &'static str = "tn/service-transport/1";
}

impl ServiceBinding {
    pub fn check(
        record: &Signed<Self>,
        network: Credential,
        target: &Target,
        now: u64,
    ) -> Result<()> {
        let body = &record.body;
        ensure!(
            (1..=4096).contains(&body.certificate.len()),
            "invalid service certificate length"
        );
        record.verify(target.service)?;
        ensure!(
            body.network == network
                && body.destination == target.destination
                && body.profile == target.profile
                && protocol::resources::versioned(&body.profile),
            "wrong service binding"
        );
        ensure!(
            body.from <= now && now < body.until,
            "inactive service binding"
        );
        Ok(())
    }
}

fn trusted(certificate: &[u8]) -> Result<RootCertStore> {
    let mut roots = RootCertStore::empty();
    roots.add(CertificateDer::from(certificate))?;
    Ok(roots)
}

// Quinn and rustls use the same ring provider in this TLS 1.3 profile.
// This provider supports classical key exchange only.
#[allow(deprecated)]
fn provider() -> std::sync::Arc<rustls::crypto::CryptoProvider> {
    rustls::crypto::ring::default_provider().into()
}

pub(super) fn client(peer: &[u8], local: Option<&Identity>) -> Result<ClientConfig> {
    let builder = ClientConfig::builder_with_provider(provider())
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_root_certificates(trusted(peer)?);
    let mut config = match local {
        Some(identity) => builder.with_client_auth_cert(identity.chain(), identity.key())?,
        None => builder.with_no_client_auth(),
    };
    config.alpn_protocols = vec![if local.is_some() { HOP } else { SERVICE }.to_vec()];
    config.enable_sni = false;
    config.enable_early_data = false;
    config.resumption = rustls::client::Resumption::disabled();
    Ok(config)
}

pub(super) fn server(local: &Identity, peer: Option<&[u8]>) -> Result<ServerConfig> {
    let builder = ServerConfig::builder_with_provider(provider())
        .with_protocol_versions(&[&rustls::version::TLS13])?;
    let builder = match peer {
        Some(pin) => {
            let verifier = rustls::server::WebPkiClientVerifier::builder_with_provider(
                trusted(pin)?.into(),
                provider(),
            )
            .build()?;
            builder.with_client_cert_verifier(verifier)
        }
        None => builder.with_no_client_auth(),
    };
    let mut config = builder.with_single_cert(local.chain(), local.key())?;
    config.alpn_protocols = vec![if peer.is_some() { HOP } else { SERVICE }.to_vec()];
    config.max_early_data_size = 0;
    config.send_tls13_tickets = 0;
    Ok(config)
}

pub(super) fn check_peer(chain: &[CertificateDer<'_>], expected: &[u8]) -> Result<()> {
    ensure!(
        chain.len() == 1 && chain[0].as_ref() == expected,
        "wrong transport certificate"
    );
    Ok(())
}

pub(super) fn check_service(state: &rustls::ClientConnection, expected: &[u8]) -> Result<()> {
    ensure!(
        state.alpn_protocol() == Some(SERVICE),
        "wrong service protocol"
    );
    check_peer(state.peer_certificates().unwrap_or_default(), expected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crypto::Wallet;
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio_rustls::{TlsAcceptor, TlsConnector};

    #[test]
    fn the_service_key_can_change_without_reassigning_the_destination() -> Result<()> {
        let network = Wallet::new()?.credential();
        let signer = Wallet::new()?;
        let target = Target {
            service: signer.credential(),
            profile: "addition/1".into(),
            destination: Id::new()?,
        };
        let proof = signer.sign(ServiceBinding {
            network,
            destination: target.destination,
            profile: target.profile.clone(),
            certificate: Identity::generate()?.certificate,
            from: 10,
            until: 20,
        })?;
        ServiceBinding::check(&proof, network, &target, 10)?;
        assert!(ServiceBinding::check(&proof, network, &target, 9).is_err());
        assert!(ServiceBinding::check(&proof, network, &target, 20).is_err());
        assert!(ServiceBinding::check(&proof, target.service, &target, 15).is_err());
        let mut replacement = proof.clone();
        replacement.body.certificate = Identity::generate()?.certificate;
        assert!(ServiceBinding::check(&replacement, network, &target, 15).is_err());
        let renewed = signer.sign(replacement.body)?;
        ServiceBinding::check(&renewed, network, &target, 15)?;
        for other in [
            Target {
                service: Wallet::for_id(signer.id())?.credential(),
                ..target.clone()
            },
            Target {
                profile: "addition/2".into(),
                ..target.clone()
            },
            Target {
                destination: Id::new()?,
                ..target.clone()
            },
        ] {
            assert!(ServiceBinding::check(&renewed, network, &other, 15).is_err());
        }
        Ok(())
    }

    #[test]
    fn only_the_pinned_service_can_receive_application_data() -> Result<()> {
        tokio::runtime::Builder::new_current_thread()
            .build()?
            .block_on(async {
                let identity = Identity::generate()?;
                for correct in [false, true] {
                    let (outbound, inbound) = tokio::io::duplex(4096);
                    let acceptor = TlsAcceptor::from(Arc::new(server(&identity, None)?));
                    let task = tokio::spawn(async move {
                        let mut stream = acceptor.accept(inbound).await?;
                        stream.read_u8().await
                    });
                    let wrong = Identity::generate()?;
                    let pin = if correct { &identity } else { &wrong }.certificate();
                    let connector = TlsConnector::from(Arc::new(client(pin, None)?));
                    let connected = connector.connect(NAME.try_into()?, outbound).await;
                    if correct {
                        let mut stream = connected?;
                        check_service(stream.get_ref().1, pin)?;
                        stream.write_u8(42).await?;
                        stream.flush().await?;
                        assert_eq!(task.await??, 42);
                    } else {
                        assert!(connected.is_err());
                        assert!(task.await?.is_err());
                    }
                }
                Ok(())
            })
    }
}
