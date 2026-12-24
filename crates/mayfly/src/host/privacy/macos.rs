use std::process::Command;

use super::Finding;

pub fn disk() -> Finding {
    judge_disk(&said_by("/usr/bin/fdesetup", &["status"]))
}

pub fn swap() -> Finding {
    judge_swap(&said_by("/usr/sbin/sysctl", &["-n", "vm.swapusage"]))
}

fn said_by(program: &str, words: &[&str]) -> Result<String, String> {
    Command::new(program)
        .args(words)
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .map_err(|error| format!("{program} could not run: {error}"))
}

fn judge_disk(answer: &Result<String, String>) -> Finding {
    match answer {
        Ok(text) if text.starts_with("FileVault is On") => {
            Finding::Safe("FileVault is on".to_owned())
        }
        Ok(text) if text.starts_with("FileVault is Off") => {
            Finding::AtRisk("FileVault is off".to_owned())
        }
        Ok(text) => Finding::Unknown(format!("FileVault gave an unknown answer: {text}")),
        Err(error) => Finding::Unknown(error.clone()),
    }
}

fn judge_swap(answer: &Result<String, String>) -> Finding {
    match answer {
        Ok(text) if text.ends_with("(encrypted)") => {
            Finding::Safe("macOS encrypts its swap files".to_owned())
        }
        Ok(text) => Finding::AtRisk(format!("swap is not marked as encrypted: {text}")),
        Err(error) => Finding::Unknown(error.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_of_macos_are_understood() {
        let disk = |text: &str| judge_disk(&Ok(text.to_owned()));
        assert!(matches!(disk("FileVault is On."), Finding::Safe(_)));
        assert!(matches!(disk("FileVault is Off."), Finding::AtRisk(_)));
        assert!(matches!(disk(""), Finding::Unknown(_)));
        let swap = |text: &str| judge_swap(&Ok(text.to_owned()));
        assert!(matches!(
            swap("total = 1024.00M  used = 1.00M  free = 1023.00M  (encrypted)"),
            Finding::Safe(_)
        ));
        assert!(matches!(swap("total = 1024.00M"), Finding::AtRisk(_)));
    }
}
