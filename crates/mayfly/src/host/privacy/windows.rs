use std::env;
use std::path::PathBuf;
use std::process::Command;

use super::Finding;

const PROTECTION: &str = "(New-Object -ComObject Shell.Application).NameSpace($env:SystemDrive).Self.ExtendedProperty('System.Volume.BitLockerProtection')";
const PAGE_FILE: [&str; 4] = [
    "query",
    r"HKLM\SYSTEM\CurrentControlSet\Control\FileSystem",
    "/v",
    "NtfsEncryptPagingFile",
];

pub fn disk() -> Finding {
    judge_disk(&said_by(
        r"WindowsPowerShell\v1.0\powershell.exe",
        &["-NoProfile", "-NonInteractive", "-Command", PROTECTION],
    ))
}

pub fn swap() -> Finding {
    let encrypted = said_by("reg.exe", &PAGE_FILE);
    judge_swap(&encrypted, &disk())
}

fn said_by(program: &str, words: &[&str]) -> Result<String, String> {
    let root =
        env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    let path = root.join("System32").join(program);
    Command::new(&path)
        .args(words)
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .map_err(|error| format!("{} could not run: {error}", path.display()))
}

fn judge_disk(answer: &Result<String, String>) -> Finding {
    match answer.as_deref() {
        Ok("1") => Finding::Safe("BitLocker protects the system drive".to_owned()),
        Ok("2") => Finding::AtRisk("BitLocker is off for the system drive".to_owned()),
        Ok(other) => Finding::Unknown(format!("BitLocker gave the state {other:?}")),
        Err(error) => Finding::Unknown(error.to_owned()),
    }
}

fn judge_swap(answer: &Result<String, String>, disk: &Finding) -> Finding {
    let encrypted = answer
        .as_ref()
        .is_ok_and(|text| text.lines().any(|line| line.trim_end().ends_with("0x1")));
    match (encrypted, disk) {
        (true, _) => Finding::Safe("Windows encrypts its paging file".to_owned()),
        (false, Finding::Safe(_)) => {
            Finding::Safe("the paging file is on the BitLocker drive".to_owned())
        }
        (false, Finding::AtRisk(_)) => {
            Finding::AtRisk("the paging file is not encrypted".to_owned())
        }
        (false, Finding::Unknown(_)) => {
            Finding::Unknown("the paging file does not say whether it is encrypted".to_owned())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_of_windows_are_understood() {
        let disk = |text: &str| judge_disk(&Ok(text.to_owned()));
        assert!(matches!(disk("1"), Finding::Safe(_)));
        assert!(matches!(disk("2"), Finding::AtRisk(_)));
        assert!(matches!(disk("0"), Finding::Unknown(_)));
        let on = Ok("    NtfsEncryptPagingFile    REG_DWORD    0x1".to_owned());
        let off = Ok("    NtfsEncryptPagingFile    REG_DWORD    0x0".to_owned());
        assert!(matches!(judge_swap(&on, &disk("2")), Finding::Safe(_)));
        assert!(matches!(judge_swap(&off, &disk("2")), Finding::AtRisk(_)));
        assert!(matches!(judge_swap(&off, &disk("1")), Finding::Safe(_)));
    }
}
