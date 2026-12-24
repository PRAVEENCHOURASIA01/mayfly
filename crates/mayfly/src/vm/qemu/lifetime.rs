use std::io;
use std::process::Command;

#[cfg(unix)]
pub fn separate(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
}

#[cfg(windows)]
pub fn separate(command: &mut Command) {
    use std::os::windows::process::CommandExt;

    use windows_sys::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP;

    command.creation_flags(CREATE_NEW_PROCESS_GROUP);
}

#[cfg(target_os = "linux")]
pub fn tie(command: &mut Command) -> io::Result<()> {
    use std::os::unix::process::CommandExt;

    use rustix::process::{Signal, set_parent_process_death_signal};

    unsafe {
        command.pre_exec(|| {
            set_parent_process_death_signal(Some(Signal::KILL)).map_err(io::Error::from)
        });
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn tie(_command: &mut Command) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "this QEMU cannot stop together with Mayfly; update it with `brew upgrade qemu`",
    ))
}

#[cfg(windows)]
pub fn tie(_command: &mut Command) -> io::Result<()> {
    use std::sync::{Mutex, PoisonError};

    static TIED: Mutex<bool> = Mutex::new(false);
    let mut tied = TIED.lock().unwrap_or_else(PoisonError::into_inner);
    if !*tied {
        enter_job()?;
        *tied = true;
    }
    Ok(())
}

#[cfg(windows)]
fn enter_job() -> io::Result<()> {
    use std::ptr;

    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let size = u32::try_from(size_of_val(&limits)).map_err(io::Error::other)?;
    let succeeded = |outcome: i32| match outcome {
        0 => Err(io::Error::last_os_error()),
        _ => Ok(()),
    };
    unsafe {
        let job = CreateJobObjectW(ptr::null(), ptr::null());
        if job.is_null() {
            return Err(io::Error::last_os_error());
        }
        succeeded(SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            ptr::from_ref(&limits).cast(),
            size,
        ))?;
        succeeded(AssignProcessToJobObject(job, GetCurrentProcess()))
    }
}
