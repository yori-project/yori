//! Classic BPF for the static x86-64 runtime. No path opens, sockets,
//! process creation or signalling. The mount namespace contains only /panel.

use libc::*;

const AUDIT_ARCH_X86_64: u32 = 0xc000_003e;
const LOAD_WORD: u16 = BPF_LD as u16 | BPF_W as u16 | BPF_ABS as u16;
const EQUAL: u16 = BPF_JMP as u16 | BPF_JEQ as u16 | BPF_K as u16;
const RETURN: u16 = BPF_RET as u16 | BPF_K as u16;

pub(super) fn policy() -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut emit = |code: u16, yes, no, value: u32| {
        bytes.extend(code.to_ne_bytes());
        bytes.extend([yes, no]);
        bytes.extend(value.to_ne_bytes());
    };
    emit(LOAD_WORD, 0, 0, std::mem::offset_of!(seccomp_data, arch) as u32);
    emit(EQUAL, 1, 0, AUDIT_ARCH_X86_64);
    emit(RETURN, 0, 0, SECCOMP_RET_KILL_PROCESS);
    emit(LOAD_WORD, 0, 0, std::mem::offset_of!(seccomp_data, nr) as u32);
    for call in [
        SYS_execve,
        SYS_exit,
        SYS_exit_group,
        SYS_arch_prctl,
        SYS_set_tid_address,
        SYS_mmap,
        SYS_munmap,
        SYS_mprotect,
        SYS_brk,
        SYS_madvise,
        SYS_mremap,
        SYS_rt_sigaction,
        SYS_rt_sigprocmask,
        SYS_rt_sigreturn,
        SYS_sigaltstack,
        SYS_read,
        SYS_write,
        SYS_readv,
        SYS_writev,
        SYS_poll,
        SYS_close,
        SYS_futex,
    ] {
        emit(EQUAL, 0, 1, call as u32);
        emit(RETURN, 0, 0, SECCOMP_RET_ALLOW);
    }
    emit(RETURN, 0, 0, SECCOMP_RET_ERRNO | EPERM as u32);
    bytes
}
