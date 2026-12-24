use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const GATEWAY_MIB: u32 = 512;
pub const FULL_DESKTOP_MIB: u32 = 4096;
pub const LITE_DESKTOP_MIB: u32 = 2048;
const HEADROOM_MIB: u64 = 512;
const MIB: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    Full,
    Lite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    Automatic,
    Lite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub profile: Profile,
    pub desktop_mib: u32,
    pub desktop_cpus: u32,
    pub gateway_cpus: u32,
}

#[derive(Debug, PartialEq, Eq, Error)]
#[error(
    "a lite session needs {needed} MB of free memory, and this computer has {available} MB. Close other programs and try again"
)]
pub struct TooSmall {
    needed: u64,
    available: u64,
}

pub fn needed(profile: Profile) -> u64 {
    (u64::from(GATEWAY_MIB + desktop_mib(profile)) + HEADROOM_MIB) * MIB
}

pub fn choose(wanted: Wanted, available: u64, processors: usize) -> Result<Size, TooSmall> {
    let profile = if wanted == Wanted::Automatic && available >= needed(Profile::Full) {
        Profile::Full
    } else if available >= needed(Profile::Lite) {
        Profile::Lite
    } else {
        return Err(TooSmall {
            needed: needed(Profile::Lite) / 1_000_000,
            available: available / 1_000_000,
        });
    };
    let half = u32::try_from(processors / 2).unwrap_or(1);
    Ok(Size {
        profile,
        desktop_mib: desktop_mib(profile),
        desktop_cpus: half.clamp(1, 4),
        gateway_cpus: half.clamp(1, 2),
    })
}

fn desktop_mib(profile: Profile) -> u32 {
    match profile {
        Profile::Full => FULL_DESKTOP_MIB,
        Profile::Lite => LITE_DESKTOP_MIB,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024 * MIB;

    #[test]
    fn plenty_of_memory_gives_a_full_session() {
        let size = choose(Wanted::Automatic, 8 * GIB, 10).unwrap();
        assert_eq!((size.profile, size.desktop_mib), (Profile::Full, 4096));
        assert_eq!((size.desktop_cpus, size.gateway_cpus), (4, 2));
    }

    #[test]
    fn little_memory_or_a_wish_gives_a_lite_session() {
        let tight = choose(Wanted::Automatic, 4 * GIB, 2).unwrap();
        let wish = choose(Wanted::Lite, 32 * GIB, 1).unwrap();
        assert_eq!(tight.profile, Profile::Lite);
        assert_eq!((wish.profile, wish.desktop_cpus), (Profile::Lite, 1));
    }

    #[test]
    fn the_limits_are_exact() {
        let full = needed(Profile::Full);
        let lite = needed(Profile::Lite);
        let at = |available| choose(Wanted::Automatic, available, 4).map(|size| size.profile);
        assert_eq!(at(full), Ok(Profile::Full));
        assert_eq!(at(full - 1), Ok(Profile::Lite));
        assert_eq!(at(lite), Ok(Profile::Lite));
        assert!(at(lite - 1).is_err());
    }
}
