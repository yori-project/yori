//! The app's own HTTPS requests: checked against the system's roots, with
//! no proxy and no redirect followed, and over within 15 seconds.

use std::time::Duration;
use ureq::Agent;
use ureq::tls::{Certificate, RootCerts, TlsConfig};

/// The longest a request takes, its answer read.
const WITHIN: Duration = Duration::from_secs(15);
/// The most bytes of an answer's headers.
const MAX_HEADER: usize = 32 * 1024;

/// Which addresses a client asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scheme {
    /// Over TLS, or not at all.
    HttpsOnly,
    /// In the clear too: a test's stand-in on this machine.
    #[cfg(any(feature = "harness", test))]
    PlainToo,
}

/// A client for a few requests: it reads the system's roots now. An answer
/// of any status is an answer, not an error.
pub(crate) fn client(scheme: Scheme) -> Agent {
    let roots = rustls_native_certs::load_native_certs();
    let certificates = roots.certs.iter().map(|der| Certificate::from_der(der).to_owned());
    let tls = TlsConfig::builder()
        .root_certs(RootCerts::from(certificates))
        .unversioned_rustls_crypto_provider(rustls::crypto::ring::default_provider().into())
        .build();
    Agent::config_builder()
        .tls_config(tls)
        .proxy(None)
        .https_only(scheme == Scheme::HttpsOnly)
        .http_status_as_error(false)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .max_response_header_size(MAX_HEADER)
        .timeout_global(Some(WITHIN))
        .build()
        .into()
}
