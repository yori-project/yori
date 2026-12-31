# AppArmor profile allowing Yori's root-owned browser helper to create
# unprivileged user namespaces for Chromium's sandbox on Ubuntu 24.04+.
abi <abi/4.0>,
include <tunables/global>

profile yori-browser /opt/yori-browser/yori-browser flags=(unconfined) {
  userns,

  include if exists <local/yori-browser>
}
