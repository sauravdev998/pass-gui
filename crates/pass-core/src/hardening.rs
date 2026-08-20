//! Refusing to write a crash dump.
//!
//! Spec 0001: every decrypted secret lives in one address space by design, so a
//! core dump is a plaintext write to disk that the secret type cannot prevent.
//! [`refuse_crash_dumps`] runs before anything else in `main`.

/// Stop the operating system writing this process's memory to disk if it
/// crashes.
///
/// On Unix the core dump size limit is set to zero. On Windows the process opts
/// out of Windows Error Reporting, which is what would otherwise collect a dump
/// and offer to send it.
///
/// Returns whether it worked. A `false` is worth telling the user about but is
/// not a reason to refuse to start: the app is still usable, it has simply lost
/// one of its defences, and refusing to run would be worse.
#[must_use]
pub fn refuse_crash_dumps() -> bool {
    let hardened = platform::refuse_crash_dumps();
    if hardened {
        tracing::debug!("crash dumps refused for this process");
    } else {
        tracing::warn!("could not refuse crash dumps; a crash could write memory to disk");
    }
    hardened
}

#[cfg(unix)]
mod platform {
    // The only unsafe in the workspace, and it is here because setting a
    // resource limit is a libc call with no safe wrapper in std.
    #[allow(unsafe_code)]
    pub(super) fn refuse_crash_dumps() -> bool {
        let limit = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // SAFETY: `limit` is a fully initialised rlimit that outlives the call,
        // and RLIMIT_CORE is a valid resource. setrlimit does not retain the
        // pointer.
        let result = unsafe { libc::setrlimit(libc::RLIMIT_CORE, &raw const limit) };
        result == 0
    }
}

#[cfg(windows)]
mod platform {
    use windows_sys::Win32::System::Diagnostics::Debug::{
        SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SetErrorMode,
    };
    use windows_sys::Win32::System::ErrorReporting::{WER_FAULT_REPORTING_NO_UI, WerSetFlags};

    // Same reasoning as the Unix arm: two Win32 calls, no safe wrapper.
    #[allow(unsafe_code)]
    pub(super) fn refuse_crash_dumps() -> bool {
        // SAFETY: both calls take plain integer flags and touch no memory this
        // process owns.
        unsafe {
            // Suppress the error dialog and the fault handler that collects a
            // dump on an unhandled exception.
            SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
            // Opt this process out of Windows Error Reporting entirely.
            WerSetFlags(WER_FAULT_REPORTING_NO_UI) == 0
        }
    }
}

#[cfg(not(any(unix, windows)))]
mod platform {
    pub(super) fn refuse_crash_dumps() -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crash_dumps_can_be_refused_on_this_platform() {
        assert!(refuse_crash_dumps(), "no way to refuse crash dumps here");
    }
}
