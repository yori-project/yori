//! Only a version tag's build can send usage reports, and none can before
//! people can read what it sends.

use anyhow::{Context, Result, ensure};

/// Where every collector takes reports, so the end of any address a build
/// could hold.
const REPORT_PATH: &str = "/v2/report";

/// Where the repository has the privacy policy.
pub const POLICY: &str = "docs/PRIVACY.md";

/// Refuse a build with no collector address to be made with that holds one.
pub fn check_without_a_collector(app: &[u8]) -> Result<()> {
    ensure!(!holds(app, REPORT_PATH), "a build that isn't a release's holds a usage collector's address");
    Ok(())
}

/// Refuse a build made with the collector `address` that doesn't hold it, or
/// that comes without the privacy `policy` or a link to it in the `readme`.
pub fn check_reporting_to(address: &str, app: &[u8], policy: Option<&str>, readme: &str) -> Result<()> {
    ensure!(
        address.starts_with("https://") && address.ends_with(REPORT_PATH),
        "{address} isn't a usage collector's address (https://…{REPORT_PATH})"
    );
    ensure!(holds(app, address), "the build doesn't hold the usage collector's address {address}");
    let policy = policy.with_context(|| format!("a build that sends usage reports needs {POLICY}"))?;
    ensure!(!policy.trim().is_empty(), "{POLICY} is empty");
    ensure!(readme.contains(&format!("]({POLICY})")), "README.md doesn't link to {POLICY}");
    Ok(())
}

fn holds(app: &[u8], text: &str) -> bool {
    app.windows(text.len()).any(|window| window == text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADDRESS: &str = "https://collector.example/v2/report";
    const POLICY_TEXT: Option<&str> = Some("# Privacy");
    const LINKED: &str = "See the [privacy policy](docs/PRIVACY.md).";

    fn built_with(address: &str) -> Vec<u8> {
        [b"\x7fELF code ".as_slice(), address.as_bytes(), b" more code"].concat()
    }

    #[test]
    fn a_build_made_with_no_address_holds_none() {
        check_without_a_collector(b"\x7fELF code").unwrap();
        for address in [ADDRESS, "http://127.0.0.1:4000/v2/report"] {
            assert!(check_without_a_collector(&built_with(address)).is_err(), "{address}");
        }
    }

    #[test]
    fn a_release_holds_the_address_it_was_built_with() {
        check_reporting_to(ADDRESS, &built_with(ADDRESS), POLICY_TEXT, LINKED).unwrap();
        for app in [b"\x7fELF code".to_vec(), built_with("https://other.example/v2/report")] {
            assert!(check_reporting_to(ADDRESS, &app, POLICY_TEXT, LINKED).is_err());
        }
    }

    #[test]
    fn a_release_reports_only_over_https_to_the_report_path() {
        for address in
            ["http://collector.example/v2/report", "https://collector.example/v1/report", "https://collector.example/"]
        {
            assert!(check_reporting_to(address, &built_with(address), POLICY_TEXT, LINKED).is_err(), "{address}");
        }
    }

    #[test]
    fn a_release_is_refused_without_a_linked_privacy_policy() {
        for (policy, readme) in [(None, LINKED), (Some(" \n"), LINKED), (POLICY_TEXT, "docs/PRIVACY.md")] {
            let checked = check_reporting_to(ADDRESS, &built_with(ADDRESS), policy, readme);
            assert!(checked.is_err(), "{policy:?} {readme:?}");
        }
    }
}
