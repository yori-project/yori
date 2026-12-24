//! The app's own HTTPS requests: checked against the system's roots, with
//! no proxy and no redirect followed, and over within 15 seconds.

use std::fmt;
use std::time::Duration;
use ureq::Agent;
use ureq::config::Config;
use ureq::http::Uri;
use ureq::tls::{Certificate, RootCerts, TlsConfig};
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};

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
    config(scheme).into()
}

/// A [`client`] that contacts nobody once `allowed` says no: it is asked
/// before an address is looked up, and again before connecting to it.
pub(crate) fn client_while(scheme: Scheme, allowed: impl Fn() -> bool + Send + Sync + 'static) -> Agent {
    let resolver = WhileAllowed { resolver: DefaultResolver::default(), allowed };
    Agent::with_parts(config(scheme), DefaultConnector::default(), resolver)
}

fn config(scheme: Scheme) -> Config {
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
}

/// Finds addresses only while `allowed`. A connection is made as soon as
/// its address is found, so this is the last word before one.
struct WhileAllowed<A> {
    resolver: DefaultResolver,
    allowed: A,
}

impl<A: Fn() -> bool> WhileAllowed<A> {
    fn check(&self) -> Result<(), ureq::Error> {
        if (self.allowed)() { Ok(()) } else { Err(ureq::Error::Other("no longer allowed".into())) }
    }
}

impl<A> fmt::Debug for WhileAllowed<A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("WhileAllowed")
    }
}

impl<A: Fn() -> bool + Send + Sync + 'static> Resolver for WhileAllowed<A> {
    fn resolve(&self, uri: &Uri, config: &Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        self.check()?;
        let found = self.resolver.resolve(uri, config, timeout)?;
        self.check()?;
        Ok(found)
    }
}
