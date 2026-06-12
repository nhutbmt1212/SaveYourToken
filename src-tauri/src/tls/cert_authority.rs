use anyhow::Result;
use rcgen::{
    BasicConstraints, Certificate, CertificateParams, DistinguishedName, DnType, IsCa, KeyPair,
    KeyUsagePurpose,
};
use std::path::{Path, PathBuf};

use super::dpapi::{protect_bytes, unprotect_bytes};

pub struct CertificateAuthority {
    cert: Certificate,
    cert_pem: String,
    cert_path: PathBuf,
    key_path: PathBuf,
}

impl CertificateAuthority {
    pub fn load_or_create(app_data_dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(app_data_dir)?;
        let cert_path = app_data_dir.join("ca_cert.pem");
        let key_path = app_data_dir.join("ca_key.enc");

        if cert_path.exists() && key_path.exists() {
            return Self::load_existing(cert_path, key_path);
        }

        Self::create_new(cert_path, key_path)
    }

    fn create_new(cert_path: PathBuf, key_path: PathBuf) -> Result<Self> {
        let mut params = CertificateParams::default();
        let mut dn = DistinguishedName::new();
        dn.push(DnType::CommonName, "SaveYourToken Local Root CA");
        dn.push(DnType::OrganizationName, "SaveYourToken");
        params.distinguished_name = dn;
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params.key_usages = vec![
            KeyUsagePurpose::DigitalSignature,
            KeyUsagePurpose::KeyCertSign,
            KeyUsagePurpose::CrlSign,
        ];

        let cert = Certificate::from_params(params)?;
        let cert_pem = cert.serialize_pem()?;
        let key_pem = cert.serialize_private_key_pem();
        let encrypted_key = protect_bytes(key_pem.as_bytes())?;

        std::fs::write(&cert_path, cert_pem.as_bytes())?;
        std::fs::write(&key_path, encrypted_key)?;

        Ok(Self {
            cert,
            cert_pem,
            cert_path,
            key_path,
        })
    }

    fn load_existing(cert_path: PathBuf, key_path: PathBuf) -> Result<Self> {
        let cert_pem = std::fs::read_to_string(&cert_path)?;
        let encrypted_key = std::fs::read(&key_path)?;
        let key_pem = String::from_utf8(unprotect_bytes(&encrypted_key)?)?;
        let key_pair = KeyPair::from_pem(&key_pem)?;
        let params = CertificateParams::from_ca_cert_pem(&cert_pem, key_pair)?;
        let cert = Certificate::from_params(params)?;
        Ok(Self {
            cert,
            cert_pem,
            cert_path,
            key_path,
        })
    }

    pub fn cert(&self) -> &Certificate {
        &self.cert
    }

    pub fn cert_pem(&self) -> &str {
        &self.cert_pem
    }

    pub fn cert_path(&self) -> &Path {
        &self.cert_path
    }

    pub fn key_path(&self) -> &Path {
        &self.key_path
    }

    pub fn install_command(&self) -> String {
        format!("certutil -addstore root \"{}\"", self.cert_path.display())
    }
}
