//! The app downloads one pinned prebuilt release. Only transport changes
//! for a controlled response. No URL or network capability goes to a panel.
use super::signed;
use crate::panel::package::Package;
use std::time::Duration;
use ureq::http::Response;
use ureq::tls::{Certificate, RootCerts, TlsConfig};
use ureq::{Agent, Body};

const MAX_BYTES: u64 = 2 * 1024 * 1024;
const CDN: &str = "https://release-assets.githubusercontent.com/";
pub(super) const NO_RELEASE: &str = "No published GitHub release or compatible asset";
const FETCH_FAILED: &str = "could not fetch the pinned panel release";
type Download = Result<Response<Body>, &'static str>;

pub(super) fn download(package: &Package) -> Result<Vec<u8>, &'static str> {
    if package.source.is_fixture() {
        let folder = std::env::var_os("YORI_TEST_PANEL").ok_or(FETCH_FAILED)?;
        return fetch(package, |url| {
            if url != asset_url(package) {
                return Err(FETCH_FAILED);
            }
            let file =
                std::fs::File::open(std::path::Path::new(&folder).join(&package.asset)).map_err(|_| FETCH_FAILED)?;
            Ok(Response::new(Body::builder().reader(file)))
        });
    }
    let agent = https()?;
    fetch(package, |url| agent.get(url).call().map_err(|_| FETCH_FAILED))
}

pub(super) fn catalog(url: &str, limit: usize) -> Result<Option<Vec<u8>>, &'static str> {
    let Ok(mut response) = https()?.get(url).header("User-Agent", "Yori-panel-host").call() else { return Ok(None) };
    match response.status().as_u16() {
        200 => response
            .body_mut()
            .with_config()
            .limit(limit as u64)
            .read_to_vec()
            .map(Some)
            .map_err(|_| "Invalid approval response"),
        404 | 500..=599 => Ok(None),
        _ => Err("Unexpected approval response"),
    }
}

pub(super) fn get(url: &str, limit: u64, asset: bool) -> Result<Vec<u8>, &'static str> {
    let client = https()?;
    let request = |url: &str| client.get(url).header("User-Agent", "Yori-panel-host").call().map_err(|_| FETCH_FAILED);
    let mut response = request(url)?;
    if asset && matches!(response.status().as_u16(), 302 | 307) {
        let location = destination(&response)?;
        response = request(location)?;
    }
    read_response(response, limit)
}
fn read_response(mut response: Response<Body>, limit: u64) -> Result<Vec<u8>, &'static str> {
    if response.status() == 404 {
        return Err(NO_RELEASE);
    }
    if response.status() != 200 {
        return Err(FETCH_FAILED);
    }
    response.body_mut().with_config().limit(limit).read_to_vec().map_err(|_| FETCH_FAILED)
}
fn destination(response: &Response<Body>) -> Result<&str, &'static str> {
    response
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .filter(|s| s.starts_with(CDN))
        .ok_or("unexpected panel release destination")
}

fn https() -> Result<Agent, &'static str> {
    if !crate::panel::SUPPORTED {
        return Err("Panels disabled");
    }
    let roots = rustls_native_certs::load_native_certs();
    let certificates = roots.certs.iter().map(|der| Certificate::from_der(der).to_owned());
    let tls = TlsConfig::builder()
        .root_certs(RootCerts::from(certificates))
        .unversioned_rustls_crypto_provider(rustls::crypto::ring::default_provider().into())
        .build();
    Ok(Agent::config_builder()
        .tls_config(tls)
        .proxy(None)
        .https_only(true)
        .http_status_as_error(false)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .max_response_header_size(32 * 1024)
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .into())
}

fn asset_url(package: &Package) -> String {
    format!("{}/releases/download/{}/{}", package.repository, package.version, package.asset)
}

fn fetch(package: &Package, mut get: impl FnMut(&str) -> Download) -> Result<Vec<u8>, &'static str> {
    let pin = package.digest.as_str();
    let mut response = get(&asset_url(package))?;
    if matches!(response.status().as_u16(), 302 | 307) {
        response = get(destination(&response)?)?;
    }
    if response.status() != 200 {
        return Err(FETCH_FAILED);
    }
    let bytes = response.body_mut().with_config().limit(MAX_BYTES).read_to_vec().map_err(|_| FETCH_FAILED)?;
    verify(&bytes, pin)?;
    Ok(bytes)
}

pub(super) fn verify(bytes: &[u8], pin: &str) -> Result<(), &'static str> {
    if signed::hash(bytes) != pin {
        return Err("panel does not match the pinned release");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_latest_release_is_not_a_signature_failure() {
        let missing =
            Response::builder().status(404).body(Body::builder().data(br#"{"message":"Not Found"}"#.to_vec())).unwrap();
        assert_eq!(read_response(missing, 1024).unwrap_err(), NO_RELEASE);
    }

    #[test]
    fn only_the_exact_platform_asset_is_accepted() {
        let package = crate::panel::package::fixtures().remove(0);
        let asset =
            std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(&package.asset))
                .unwrap();
        let mut calls = 0;
        let result = fetch(&package, |url| {
            calls += 1;
            if calls == 1 {
                assert_eq!(
                    url,
                    format!("{}/releases/download/{}/{}", package.repository, package.version, package.asset)
                );
                return Ok(Response::builder()
                    .status(302)
                    .header("location", format!("{CDN}asset"))
                    .body(Body::builder().data([]))
                    .unwrap());
            }
            assert_eq!(url, format!("{CDN}asset"));
            Ok(Response::new(Body::builder().data(asset.clone())))
        });
        assert_eq!(result.unwrap(), asset.as_slice());
        let other = crate::panel::package::fixtures().remove(1);
        assert!(fetch(&other, |_| Ok(Response::new(Body::builder().data(asset.clone())))).is_err());
        let mut modified = asset.to_vec();
        modified[0] ^= 1;
        let altered = fetch(&package, |_| Ok(Response::new(Body::builder().data(modified.clone()))));
        assert_eq!(altered.unwrap_err(), "panel does not match the pinned release");
        let oversized = fetch(&package, |_| Ok(Response::new(Body::builder().data(vec![0; MAX_BYTES as usize + 1]))));
        assert_eq!(oversized.unwrap_err(), FETCH_FAILED);
    }

    #[test]
    fn unavailable_release_and_redirect_chains_fail_closed() {
        let package = crate::panel::package::fixtures().remove(0);
        assert_eq!(fetch(&package, |_| Err(FETCH_FAILED)).unwrap_err(), FETCH_FAILED);
        for (status, expected) in [(404, 1), (307, 2)] {
            let mut calls = 0;
            let result = fetch(&package, |_| {
                calls += 1;
                assert!(calls <= expected);
                Ok(Response::builder()
                    .status(status)
                    .header("location", format!("{CDN}asset"))
                    .body(Body::builder().data([]))
                    .unwrap())
            });
            assert_eq!(result.unwrap_err(), FETCH_FAILED);
            assert_eq!(calls, expected);
        }
    }

    #[test]
    fn rejects_redirects_before_a_second_request() {
        let package = crate::panel::package::fixtures().remove(0);
        let mut calls = 0;
        let result = fetch(&package, |_| {
            calls += 1;
            Ok(Response::builder()
                .status(302)
                .header("location", "https://release-assets.githubusercontent.com.example.invalid/asset")
                .body(Body::builder().data([]))
                .unwrap())
        });
        assert!(result.is_err());
        assert_eq!(calls, 1);
    }
}
