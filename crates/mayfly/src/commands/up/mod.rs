mod console;
mod narrator;
mod plain;

use std::thread;

pub use console::theme::ThemeName;

use super::signals::Signals;
use super::{CommandError, Outcome, bridge, trusted_keys};
use crate::exit::Exit;
use crate::home::Home;
use crate::host::memory;
use crate::host::{Host, accelerator, qemu};
use crate::release::Rollback;
use crate::session::size::{self, Size, Wanted};
use crate::session::state::Ending;
use crate::session::{Plan, Session};
use crate::vm::Window;
use crate::vm::qemu::Execution;

#[derive(Debug)]
pub struct Options {
    pub lite: bool,
    pub bridge: Option<bridge::Choice>,
    pub allow_emulation: bool,
    pub allow_older_release: bool,
    pub keep_on_sleep: bool,
    pub full_screen: bool,
    pub plain: bool,
    pub no_anim: bool,
    pub theme: Option<ThemeName>,
}

pub fn run(options: &Options) -> Outcome {
    let signals = Signals::listen()?;
    let plan = plan(options)?;
    let home = plan.home.clone();
    let session = Session::start(plan)?;
    let ending = if options.plain || !console::is_possible() {
        plain::watch(session, &signals)?
    } else {
        let look = console::Look {
            theme: options.theme,
            animate: !options.no_anim,
        };
        console::watch(session, &signals, &home, &look)?
    };
    Ok(match ending {
        Ending::Burned | Ending::DesktopClosed | Ending::ComputerSlept => Exit::Success,
        Ending::LeakFound => Exit::LeakFound,
        Ending::NotVerified(_) => Exit::NotVerified,
        Ending::Failed(_) => Exit::Failure,
    })
}

fn plan(options: &Options) -> Result<Plan, CommandError> {
    let not_ready = |message: String| CommandError::new(Exit::HostNotReady, message);
    let home = Home::locate()?;
    let host = Host::CURRENT;
    let program = qemu::locate(host).map_err(|error| not_ready(error.to_string()))?;
    let execution = match accelerator::detect(host.system) {
        Ok(found) => Execution::Accelerated(found),
        Err(_) if options.allow_emulation => Execution::Emulated,
        Err(missing) => {
            return Err(not_ready(format!(
                "{}. {} To run very slowly without it, add --allow-emulation",
                missing.reason, missing.remedy
            )));
        }
    };
    Ok(Plan {
        keys: trusted_keys()?,
        rollback: if options.allow_older_release {
            Rollback::AllowOnce
        } else {
            Rollback::Refuse
        },
        size: fit(options.lite).map_err(not_ready)?,
        bridge: bridge::resolve(&home, options.bridge)?,
        qemu: program.path,
        execution,
        window: window(options.full_screen),
        keep_on_sleep: options.keep_on_sleep,
        home,
    })
}

fn fit(lite: bool) -> Result<Size, String> {
    let wanted = if lite {
        Wanted::Lite
    } else {
        Wanted::Automatic
    };
    let memory = memory::read()?;
    let processors = thread::available_parallelism().map_or(1, usize::from);
    size::choose(wanted, memory.available, processors).map_err(|error| error.to_string())
}

#[cfg(feature = "diagnostics")]
fn window(full_screen: bool) -> Window {
    if std::env::var_os("MAYFLY_TEST_HIDDEN").is_some() {
        Window::Hidden
    } else {
        visible(full_screen)
    }
}

#[cfg(not(feature = "diagnostics"))]
fn window(full_screen: bool) -> Window {
    visible(full_screen)
}

fn visible(full_screen: bool) -> Window {
    if full_screen {
        Window::FullScreen
    } else {
        Window::Native
    }
}
