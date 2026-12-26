//! The fonts Yori offers to a system that has none for a language's region:
//! which they are, fetching one and keeping it. Its own module as the one
//! place a font comes from anywhere but the system or the app itself.

mod fetch;
mod kept;

pub use fetch::fetch;
pub use kept::{keep, kept};

use crate::https::Scheme;
use crate::language::FontRegion;

/// A font on offer. Only a file with exactly these bytes is ever used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    /// Its name, as the person is asked.
    pub family: &'static str,
    /// Its file in the app's own folder.
    file: &'static str,
    /// How many bytes it has.
    pub bytes: u64,
    sha256: &'static str,
    /// Where its publisher keeps it, and how it is asked for: an address that
    /// always gives the same version.
    from: String,
    scheme: Scheme,
    /// The system's own fonts for the region count as absent: for a test, on
    /// a machine that has some.
    pub alone: bool,
}

#[cfg(not(feature = "harness"))]
const PUBLISHED: &str = "https://raw.githubusercontent.com/google/fonts/\
    295d98a7a0c17c68f1341eaeea354e7960ea70d3/ofl/notosansjp/NotoSansJP%5Bwght%5D.ttf";

/// The font on offer for `region`: only on Linux, as the other systems ship
/// one for each.
#[cfg(not(feature = "harness"))]
pub fn offered(region: FontRegion) -> Option<Offered> {
    (cfg!(target_os = "linux") && region == FontRegion::Japan).then(|| Offered {
        family: "Noto Sans JP",
        file: "NotoSansJP-wght.ttf",
        bytes: 9_589_900,
        sha256: "c2f3b4d463500a2ddcd3849cded1fceeb9fd6d1c32e6cbecd568453ba50fc68f",
        from: PUBLISHED.into(),
        scheme: Scheme::HttpsOnly,
        alone: false,
    })
}

/// A harness build's: only a small font from a stand-in on this machine, as
/// the harness names it, so no test ever asks its publisher.
#[cfg(feature = "harness")]
pub fn offered(region: FontRegion) -> Option<Offered> {
    let from = std::env::var("YORI_TEST_FONTS").ok()?;
    (region == FontRegion::Japan && crate::https::is_this_machine(&from)).then(|| Offered::for_tests(&from))
}

impl Offered {
    /// The fixture `variable-japanese.ttf`, from the server at `from`.
    #[cfg(any(feature = "harness", test))]
    fn for_tests(from: &str) -> Offered {
        Offered {
            family: "Yori Test Sans JP",
            file: "variable-japanese.ttf",
            bytes: 1192,
            sha256: "7a2947c469e0e11055dbaa20df05515134093a19f7a0e19f81134ec1aa5a0481",
            from: format!("{from}/variable-japanese.ttf"),
            scheme: Scheme::PlainToo,
            alone: true,
        }
    }

    /// Whether `bytes` are this font's.
    fn is(&self, bytes: &[u8]) -> bool {
        use sha2::Digest as _;
        let hash: String = sha2::Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect();
        hash == self.sha256
    }
}

#[cfg(test)]
mod tests;
