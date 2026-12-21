//! The certificate of the web page itself.
use crate::client::fingerprint;
use crate::config::{computer_name, own_address, Config};
use crate::files::{as_owner, private_dir, private_write};
use rustls::pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer};
use rustls::ServerConfig;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn own_files(data: &Path) -> (PathBuf, PathBuf) {
    (data.join("tls").join("cert.pem"), data.join("tls").join("key.pem"))
}

/// Makes a self-signed certificate for this computer, valid for ten years.
pub fn new_cert(config: &Config) -> Result<(), String> {
    let fail = |e: rcgen::Error| format!("Cannot create a certificate: {e}");
    let mut names = vec!["localhost".to_string(), "127.0.0.1".to_string()];
    names.extend(computer_name().filter(|n| n.is_ascii()));
    names.extend(own_address().map(|a| a.to_string()));
    names.extend(config.hosts.iter().filter(|n| n.is_ascii()).cloned());
    names.dedup();
    let key = rcgen::KeyPair::generate().map_err(fail)?;
    let mut p = rcgen::CertificateParams::new(names).map_err(fail)?;
    p.distinguished_name = rcgen::DistinguishedName::new();
    p.distinguished_name.push(rcgen::DnType::CommonName, "MikroTik Web Overseer");
    p.extended_key_usages = vec![rcgen::ExtendedKeyUsagePurpose::ServerAuth];
    // rcgen counts calendar dates; `year` comes from the clock.
    let today = crate::log::utc_now();
    let part = |r: std::ops::Range<usize>| today[r].parse::<i32>().unwrap_or(1);
    let (y, m) = (part(0..4), part(5..7) as u8);
    p.not_before = rcgen::date_time_ymd(y, m, 1);
    p.not_after = rcgen::date_time_ymd(y + 10, m, 1);
    let cert = p.self_signed(&key).map_err(fail)?;
    let (cert_file, key_file) = own_files(&config.data);
    private_dir(cert_file.parent().unwrap())?;
    private_write(&key_file, key.serialize_pem().as_bytes())?;
    private_write(&cert_file, cert.pem().as_bytes())
}

/// The server settings and the SHA-256 fingerprint. Creates a certificate when there is none yet.
pub fn load(config: &Config) -> Result<(Arc<ServerConfig>, String), String> {
    let (cert_file, key_file) = match &config.cert {
        Some(own) => own.clone(),
        None => {
            let own = own_files(&config.data);
            if !own.0.exists() && !own.1.exists() {
                new_cert(config)?;
            }
            own
        }
    };
    let bad = |f: &Path, e: String| format!("Cannot use the certificate file {}: {e}", f.display());
    let chain: Vec<CertificateDer> = CertificateDer::pem_file_iter(&cert_file)
        .and_then(|i| i.collect())
        .map_err(|e| bad(&cert_file, e.to_string()))?;
    let print = fingerprint(chain.first().ok_or_else(|| bad(&cert_file, "it has no certificate".into()))?);
    let key = PrivateKeyDer::from_pem_file(&key_file).map_err(|e| bad(&key_file, e.to_string()))?;
    let server = check_pair(chain, key).map_err(|e| bad(&cert_file, format!("{e}. Do the certificate and the key belong together?")))?;
    Ok((server, print))
}

/// Server settings for a certificate chain and its key. Fails when the key does not belong to the first certificate.
/// Used for this page's own certificate, for a certificate pushed to a router, and by the simulated routers.
pub fn check_pair(chain: Vec<CertificateDer<'static>>, key: PrivateKeyDer<'static>) -> Result<Arc<ServerConfig>, String> {
    #[allow(deprecated)]
    let mut server = ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .expect("TLS versions")
        .with_no_client_auth()
        .with_single_cert(chain, key)
        .map_err(|e| e.to_string())?;
    server.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Arc::new(server))
}

/// What people want to know about a certificate. The times are in seconds since 1970.
pub struct About {
    pub issuer: String,
    pub from: u64,
    pub until: u64,
    pub fingerprint: String,
}

/// One DER element: its tag, its content and what follows it.
fn element(der: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = der.split_first()?;
    let (&len, rest) = rest.split_first()?;
    let (len, rest) = if len < 0x80 {
        (len as usize, rest)
    } else {
        let (bytes, rest) = rest.split_at_checked((len & 0x7f) as usize).filter(|(b, _)| (1..=4).contains(&b.len()))?;
        (bytes.iter().fold(0, |n, b| n << 8 | *b as usize), rest)
    };
    let (content, rest) = rest.split_at_checked(len)?;
    Some((tag, content, rest))
}

/// UTCTime (YYMMDDhhmmssZ) or GeneralizedTime (YYYYMMDDhhmmssZ).
fn seconds(tag: u8, time: &[u8]) -> Option<u64> {
    let t = std::str::from_utf8(time).ok()?.strip_suffix('Z')?;
    let t = match tag {
        0x17 if t.len() == 12 => format!("{}{t}", if t < "50" { "20" } else { "19" }),
        0x18 if t.len() == 14 => t.to_string(),
        _ => return None,
    };
    if !t.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n = |r: std::ops::Range<usize>| t[r].parse::<i64>().unwrap_or(0);
    // Calendar date to days (Howard Hinnant's days_from_civil).
    let (y, m, d) = (n(0..4) - i64::from(n(4..6) <= 2), n(4..6), n(6..8));
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let days = era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
    u64::try_from(days * 86400 + n(8..10) * 3600 + n(10..12) * 60 + n(12..14)).ok()
}

pub fn about(cert: &CertificateDer) -> Option<About> {
    let (_, whole, _) = element(cert)?;
    let (_, mut rest, _) = element(whole)?;
    // The version is optional. Serial number and algorithm follow.
    if rest.first() == Some(&0xa0) {
        rest = element(rest)?.2;
    }
    rest = element(element(rest)?.2)?.2;
    let (_, mut names, rest) = element(rest)?;
    let (_, times, _) = element(rest)?;
    let (from_tag, from, times) = element(times)?;
    let (until_tag, until, _) = element(times)?;
    // The common name of the issuer, or else its organization.
    let (mut common, mut organization) = (None, None);
    while let Some((_, set, next)) = element(names) {
        names = next;
        let pair = element(set).and_then(|(_, pair, _)| element(pair)).and_then(|(_, oid, v)| Some((oid, element(v)?.1)));
        let Some((oid, value)) = pair else { continue };
        let value = Some(String::from_utf8_lossy(value).into_owned());
        match oid {
            [0x55, 4, 3] => common = value,
            [0x55, 4, 10] => organization = value,
            _ => {}
        }
    }
    let issuer = common.or(organization).unwrap_or_default();
    Some(About { issuer, from: seconds(from_tag, from)?, until: seconds(until_tag, until)?, fingerprint: fingerprint(cert) })
}

/// Whether browsers accept this certificate for the name, also through a wildcard.
pub fn covers(cert: &CertificateDer, name: &str) -> bool {
    let Ok(name) = rustls::pki_types::ServerName::try_from(name) else { return false };
    rustls::server::ParsedCertificate::try_from(cert).is_ok_and(|c| rustls::client::verify_server_name(&c, &name).is_ok())
}

/// `mt-web use-cert CERT KEY`: checks the pair with the same code the server uses, copies it into the data folder
/// (`tls/own-cert.pem`, `tls/own-key.pem`, readable only by the owner of the data folder) and names the copies in the
/// settings file. If anything is wrong, nothing is changed. Returns the SHA-256 fingerprint.
pub fn use_cert(config: &Config, settings: &Path, cert: &Path, key: &Path) -> Result<String, String> {
    let read = |f: &Path| std::fs::read(f).map_err(|e| format!("Cannot read {}: {e}. Nothing was changed", f.display()));
    let (cert_pem, key_pem) = (read(cert)?, read(key)?);
    let dir = std::path::absolute(config.data.join("tls")).map_err(|e| e.to_string())?;
    let (own_cert, own_key) = (dir.join("own-cert.pem"), dir.join("own-key.pem"));
    let new = |f: &Path| PathBuf::from(format!("{}.new", f.display()));
    let (new_cert, new_key) = (new(&own_cert), new(&own_key));
    let clean = || {
        let _ = std::fs::remove_file(&new_cert);
        let _ = std::fs::remove_file(&new_key);
    };
    // The copies are checked, not the originals, so that what is used is exactly what was checked.
    // Everything in the data folder is done as its owner, only the settings file is written as root.
    let print = as_owner(&config.data, || {
        private_dir(&dir)
            .and_then(|_| private_write(&new_cert, &cert_pem))
            .and_then(|_| private_write(&new_key, &key_pem))
            .and_then(|_| load(&Config { cert: Some((new_cert.clone(), new_key.clone())), ..config.clone() }).map(|(_, print)| print))
            .inspect_err(|_| clean())
    })
    .map_err(|e| format!("{e}\nNothing was changed."))?;
    // The settings are checked before the files are renamed, so a bad settings file changes nothing either.
    let values = [("MT_WEB_CERT", own_cert.display().to_string()), ("MT_WEB_KEY", own_key.display().to_string())];
    let text = match crate::config::with_values(settings, &values) {
        Ok(t) => t,
        Err(e) => {
            let _ = as_owner(&config.data, || Ok(clean()));
            return Err(format!("{e}\nNothing was changed."));
        }
    };
    let rename = |a: &Path, b: &Path| std::fs::rename(a, b).map_err(|e| format!("Cannot save {}: {e}", b.display()));
    as_owner(&config.data, || rename(&new_key, &own_key).and_then(|_| rename(&new_cert, &own_cert)))?;
    crate::config::replace_file(settings, &text)?;
    Ok(print)
}
