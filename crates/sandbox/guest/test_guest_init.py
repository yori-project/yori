"""Unit tests for sandbox guest init binary staging and clock sync."""

import importlib.machinery, importlib.util, os, sys, tempfile, unittest

GUEST_DIR = os.path.dirname(os.path.abspath(__file__))
if GUEST_DIR not in sys.path:
    sys.path.insert(0, GUEST_DIR)

import yori_sandbox_vsock as vsock


def load_init_module():
    path = os.path.join(GUEST_DIR, "yori-sandbox-init")
    loader = importlib.machinery.SourceFileLoader("yori_sandbox_init", path)
    spec = importlib.util.spec_from_loader(loader.name, loader)
    mod = importlib.util.module_from_spec(spec)
    loader.exec_module(mod)
    return mod


init_mod = load_init_module()


class InstallYoriBinaryTests(unittest.TestCase):
    def test_migrates_legacy_root_binary_to_user_local_bin_and_symlinks(self):
        with tempfile.TemporaryDirectory() as tmp:
            seed = os.path.join(tmp, "seed")
            home = os.path.join(tmp, "home")
            legacy = os.path.join(tmp, "usr", "local", "bin", "yori")
            os.makedirs(seed)
            os.makedirs(home)
            os.makedirs(os.path.dirname(legacy))
            with open(legacy, "wb") as f:
                f.write(b"v0.2.4-binary")

            target = init_mod.install_yori_binary(seed, home, legacy)
            self.assertEqual(target, os.path.join(home, ".local", "bin", "yori"))
            self.assertTrue(os.path.isfile(target))
            with open(target, "rb") as f:
                self.assertEqual(f.read(), b"v0.2.4-binary")
            self.assertTrue(os.path.islink(legacy))
            self.assertEqual(os.readlink(legacy), target)

    def test_preserves_updated_binary_across_reboots_when_no_seed_binary(self):
        with tempfile.TemporaryDirectory() as tmp:
            seed = os.path.join(tmp, "seed")
            home = os.path.join(tmp, "home")
            legacy = os.path.join(tmp, "usr", "local", "bin", "yori")
            target = os.path.join(home, ".local", "bin", "yori")
            os.makedirs(seed)
            os.makedirs(os.path.dirname(target))
            os.makedirs(os.path.dirname(legacy))
            with open(target, "wb") as f:
                f.write(b"v0.2.6-updated")
            with open(legacy, "wb") as f:
                f.write(b"v0.2.4-old")

            init_mod.install_yori_binary(seed, home, legacy)
            with open(target, "rb") as f:
                self.assertEqual(f.read(), b"v0.2.6-updated")
            self.assertTrue(os.path.islink(legacy))
            self.assertEqual(os.readlink(legacy), target)

    def test_staged_seed_binary_overrides_existing_target(self):
        with tempfile.TemporaryDirectory() as tmp:
            seed = os.path.join(tmp, "seed")
            home = os.path.join(tmp, "home")
            legacy = os.path.join(tmp, "usr", "local", "bin", "yori")
            target = os.path.join(home, ".local", "bin", "yori")
            os.makedirs(seed)
            os.makedirs(os.path.dirname(target))
            with open(target, "wb") as f:
                f.write(b"v0.2.4-old")
            with open(os.path.join(seed, "yori-linux-aarch64"), "wb") as f:
                f.write(b"v0.2.7-staged")

            init_mod.install_yori_binary(seed, home, legacy)
            with open(target, "rb") as f:
                self.assertEqual(f.read(), b"v0.2.7-staged")
            self.assertEqual(os.readlink(legacy), target)


class SyncClockTests(unittest.TestCase):
    def test_steps_clock_when_drifted_beyond_threshold(self):
        applied = []
        logs = []
        ok = vsock.handle_sync_clock(
            1_798_665_304.5,
            logs.append,
            now_fn=lambda: 1_798_596_694.0,
            set_fn=applied.append,
        )
        self.assertTrue(ok)
        self.assertEqual(applied, [1_798_665_304.5])
        self.assertTrue(any("clock synced" in line for line in logs))

    def test_ignores_small_drift_and_invalid_values(self):
        applied = []
        self.assertFalse(vsock.handle_sync_clock(1_798_665_301.0, lambda _: None, now_fn=lambda: 1_798_665_300.0, set_fn=applied.append))
        self.assertFalse(vsock.handle_sync_clock(0, lambda _: None, now_fn=lambda: 1_798_665_300.0, set_fn=applied.append))
        self.assertFalse(vsock.handle_sync_clock(True, lambda _: None, now_fn=lambda: 1_798_665_300.0, set_fn=applied.append))
        self.assertFalse(vsock.handle_sync_clock(float("nan"), lambda _: None, now_fn=lambda: 1_798_665_300.0, set_fn=applied.append))
        self.assertEqual(applied, [])


if __name__ == "__main__":
    unittest.main()
