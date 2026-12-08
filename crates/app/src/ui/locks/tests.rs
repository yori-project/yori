use super::*;

#[test]
fn caps_lock_is_xkbs_lock_and_num_lock_its_mod2() {
    assert_eq!(LockState::from_locked_mods(0), LockState::default());
    assert_eq!(LockState::from_locked_mods(0x02), LockState { caps: true, num: false });
    assert_eq!(LockState::from_locked_mods(0x10), LockState { caps: false, num: true });
    assert_eq!(LockState::from_locked_mods(0x12 | 0x01 | 0x04), LockState { caps: true, num: true });
    // Shift, Control, Mod1 (Alt) and Mod4 (Super) aren't locks.
    assert_eq!(LockState::from_locked_mods(0x01 | 0x04 | 0x08 | 0x40), LockState::default());
}
