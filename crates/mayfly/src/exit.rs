use std::process::ExitCode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    Success,
    Failure,
    HostNotReady,
    NoSession,
    AlreadyRunning,
    NotVerified,
    LeakFound,
}

impl Exit {
    pub fn code(self) -> u8 {
        match self {
            Exit::Success => 0,
            Exit::Failure => 1,
            Exit::HostNotReady => 3,
            Exit::NoSession => 4,
            Exit::AlreadyRunning => 5,
            Exit::NotVerified => 6,
            Exit::LeakFound => 7,
        }
    }
}

impl From<Exit> for ExitCode {
    fn from(exit: Exit) -> Self {
        ExitCode::from(exit.code())
    }
}
