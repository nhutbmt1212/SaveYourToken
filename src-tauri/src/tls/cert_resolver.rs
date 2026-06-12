use anyhow::Result;
use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair, SanType};
use rustls::server::ResolvesServerCert;
use rustls::sign::CertifiedKey;
use rustls::PrivateKey;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use super::cert_authority::CertificateAuthority;

pub struct CertResolver {
    ca: Arc<CertificateAuthority>,
    cache: Mutex<HashMap<String, Arc<CertifiedKey>>>,
}

impl CertResolver {
    pub fn new(ca: Arc<CertificateAuthority>) -> Self {
        Self {
            ca,
            cache: Mutex::new(HashMap::new()),
        }
    }

    fn generate_host_cert(&self, hostname: &str) -> Result<Arc<CertifiedKey>> {
        let mut params = CertificateParams::default();
        let mut dn = DistinguishedName::new();
        dn.push(DnType::CommonName, hostname);
        params.distinguished_name = dn;
        params.subject_alt_names = vec![SanType::DnsName(hostname.to_string())];

        let host_key_pair = KeyPair::generate(&rcgen::PKCS_ECDSA_P256_SHA256)?;
        params.key_pair = Some(host_key_pair);

        let host_cert = rcgen::Certificate::from_params(params)?;
        let host_cert_pem = host_cert.serialize_pem_with_signer(self.ca.cert())?;
        let host_key_pem = host_cert.serialize_private_key_pem();

        let certs = vec![rustls::Certificate(host_cert_pem.as_bytes().to_vec())];
        let key = PrivateKey(host_key_pem.as_bytes().to_vec());
        let signing_key = rustls::sign::any_supported_type(&key)
            .map_err(|_| anyhow::anyhow!("failed to parse private key"))?;

        Ok(Arc::new(CertifiedKey::new(certs, signing_key)))
    }


    pub fn resolve(&self, hostname: &str) -> Result<Arc<CertifiedKey>> {
        let mut cache = self.cache.lock().unwrap();
        if let Some(cert) = cache.get(hostname) {
            return Ok(Arc::clone(cert));
        }

        let cert = self.generate_host_cert(hostname)?;
        cache.insert(hostname.to_string(), Arc::clone(&cert));
        Ok(cert)
    }
}

impl ResolvesServerCert for CertResolver {
    fn resolve(&self, client_hello: rustls::server::ClientHello) -> Option<Arc<CertifiedKey>> {
        let hostname = client_hello.server_name()?;
        self.resolve(hostname).ok()
    }
}
