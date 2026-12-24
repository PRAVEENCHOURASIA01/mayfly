use std::fmt::Display;
use std::sync::{Mutex, MutexGuard, PoisonError};

static HELD: Mutex<Option<Vec<String>>> = Mutex::new(None);

pub fn report(problem: impl Display) {
    match held().as_mut() {
        Some(waiting) => waiting.push(problem.to_string()),
        None => eprintln!("mayfly: {problem}"),
    }
}

#[derive(Debug)]
pub struct Hold(());

impl Hold {
    pub fn start() -> Self {
        held().get_or_insert_default();
        Hold(())
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        for problem in held().take().unwrap_or_default() {
            eprintln!("mayfly: {problem}");
        }
    }
}

fn held() -> MutexGuard<'static, Option<Vec<String>>> {
    HELD.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn problems_wait_until_the_screen_is_free() {
        let hold = Hold::start();
        report("a folder could not be removed");
        let waits = |text: &str| {
            held()
                .as_ref()
                .is_some_and(|all| all.iter().any(|one| one == text))
        };
        assert!(waits("a folder could not be removed"));
        drop(hold);
        assert!(held().is_none());
    }
}
