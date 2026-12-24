use std::env;

use super::SessionDirectory;
use crate::vm::{Diagnostics, Role, with_shell};

pub fn consoles(
    command_line: String,
    role: Role,
    directory: &SessionDirectory,
) -> (String, Diagnostics) {
    if env::var_os("MAYFLY_TEST_CONSOLES").is_none() {
        return (command_line, Diagnostics::default());
    }
    let console = directory.path().join(format!("{role}-console.sock"));
    let diagnostics = Diagnostics {
        console: Some(console),
        start_without_console: true,
        control: (role == Role::Desktop).then(|| directory.path().join("control.sock")),
        ..Diagnostics::default()
    };
    (with_shell(&command_line), diagnostics)
}
