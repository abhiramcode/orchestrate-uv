//! Kill a child process *and its descendants* (docs/PLATFORM_SUPPORT.md → Process specifics).
//!
//! - Windows: the child is assigned to a Job Object; killing terminates the job.
//!   `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` also cleans up if the app exits mid-operation.
//! - Unix: the child leads its own process group (`process_group(0)` at spawn);
//!   killing sends SIGTERM to the group, then SIGKILL after a grace period.

use tokio::process::Child;

pub(crate) struct ProcessTree {
    #[cfg(windows)]
    job: Option<windows::Job>,
    #[cfg(unix)]
    pgid: Option<i32>,
}

impl ProcessTree {
    pub(crate) fn attach(child: &Child) -> Self {
        #[cfg(windows)]
        {
            let job = child
                .raw_handle()
                .and_then(|h| windows::Job::for_process(h).ok());
            if job.is_none() {
                tracing::warn!(
                    "could not assign child to a job object; cancellation kills only the direct child"
                );
            }
            Self { job }
        }
        #[cfg(unix)]
        {
            Self {
                pgid: child.id().map(|id| id as i32),
            }
        }
        #[cfg(not(any(windows, unix)))]
        {
            let _ = child;
            Self {}
        }
    }

    pub(crate) async fn kill(&self, child: &mut Child) {
        #[cfg(windows)]
        if let Some(job) = &self.job {
            job.terminate();
        }

        #[cfg(unix)]
        if let Some(pgid) = self.pgid {
            // SAFETY: killpg only sends a signal to a process group we created at spawn.
            unsafe {
                libc::killpg(pgid, libc::SIGTERM);
            }
            let exited =
                tokio::time::timeout(std::time::Duration::from_secs(3), child.wait()).await;
            if exited.is_err() {
                // SAFETY: as above.
                unsafe {
                    libc::killpg(pgid, libc::SIGKILL);
                }
            }
        }

        // Always make sure the direct child is gone and reaped.
        let _ = child.start_kill();
        let _ = child.wait().await;
    }
}

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::ptr::null;

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject,
    };

    pub(super) struct Job(HANDLE);

    // SAFETY: a job object handle can be used from any thread.
    unsafe impl Send for Job {}
    unsafe impl Sync for Job {}

    impl Job {
        pub(super) fn for_process(process: *mut c_void) -> std::io::Result<Self> {
            // SAFETY: plain Win32 calls; every handle is checked and owned by `Job` (closed on drop).
            unsafe {
                let handle = CreateJobObjectW(null(), null());
                if handle.is_null() {
                    return Err(std::io::Error::last_os_error());
                }
                let job = Job(handle);

                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                if SetInformationJobObject(
                    job.0,
                    JobObjectExtendedLimitInformation,
                    &info as *const _ as *const c_void,
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                ) == 0
                {
                    return Err(std::io::Error::last_os_error());
                }
                if AssignProcessToJobObject(job.0, process as HANDLE) == 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(job)
            }
        }

        pub(super) fn terminate(&self) {
            // SAFETY: valid job handle owned by self.
            unsafe {
                TerminateJobObject(self.0, 1);
            }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: valid handle owned by self; closing it kills any leftover processes (KILL_ON_JOB_CLOSE).
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}
