use std::net::Ipv4Addr;

const SHORTEST_CIRCUIT: usize = 3;

#[derive(Debug, PartialEq, Eq)]
pub struct Bootstrap {
    pub percent: u8,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Built {
    pub id: u64,
    pub relays: Vec<(String, String)>,
}

pub fn parse_bootstrap(phase: &str) -> Option<Bootstrap> {
    let percent = phase
        .split(' ')
        .find_map(|word| word.strip_prefix("PROGRESS="))?
        .parse()
        .ok()
        .filter(|percent| *percent <= 100)?;
    let summary = phase
        .split_once("SUMMARY=\"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(summary, _)| summary.to_owned())
        .unwrap_or_default();
    Some(Bootstrap { percent, summary })
}

pub fn choose_circuit(circuits: &[String], streams: &[String]) -> Option<Built> {
    let built: Vec<Built> = circuits.iter().filter_map(|line| built(line)).collect();
    let in_use = streams
        .iter()
        .filter_map(|line| carried_by(line))
        .max_by_key(|(stream, _)| *stream)
        .and_then(|(_, circuit)| built.iter().find(|built| built.id == circuit));
    in_use
        .or_else(|| built.iter().max_by_key(|built| built.id))
        .cloned()
}

pub fn relay_address(entry: &[String]) -> Option<Ipv4Addr> {
    entry
        .iter()
        .find_map(|line| line.strip_prefix("r "))?
        .split(' ')
        .find_map(|word| word.parse().ok())
}

fn built(line: &str) -> Option<Built> {
    let mut words = line.split(' ');
    let id = words.next()?.parse().ok()?;
    if words.next()? != "BUILT" {
        return None;
    }
    let relays: Vec<(String, String)> = words
        .next()?
        .split(',')
        .filter_map(|relay| relay.strip_prefix('$'))
        .map(|relay| {
            let (fingerprint, name) = relay.split_once(['~', '=']).unwrap_or((relay, "Unnamed"));
            (fingerprint.to_owned(), name.to_owned())
        })
        .collect();
    let mut general = false;
    for word in words {
        if let Some(flags) = word.strip_prefix("BUILD_FLAGS=") {
            if flags.split(',').any(|flag| flag == "IS_INTERNAL") {
                return None;
            }
        } else if let Some(purpose) = word.strip_prefix("PURPOSE=") {
            general = matches!(purpose, "GENERAL" | "CONFLUX_LINKED");
        }
    }
    (general && relays.len() >= SHORTEST_CIRCUIT).then_some(Built { id, relays })
}

fn carried_by(line: &str) -> Option<(u64, u64)> {
    let mut words = line.split(' ');
    let stream = words.next()?.parse().ok()?;
    if words.next()? != "SUCCEEDED" {
        return None;
    }
    let circuit = words.next()?.parse().ok()?;
    (circuit != 0).then_some((stream, circuit))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATH: &str = "$AAAA~first,$BBBB~second,$CCCC~third";

    fn lines(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|line| (*line).to_owned()).collect()
    }

    #[test]
    fn progress_and_summary_are_read() {
        let phase = "NOTICE BOOTSTRAP PROGRESS=75 TAG=enough_dirinfo SUMMARY=\"Loaded enough directory info to build circuits\"";
        assert_eq!(
            parse_bootstrap(phase),
            Some(Bootstrap {
                percent: 75,
                summary: "Loaded enough directory info to build circuits".to_owned()
            })
        );
        assert_eq!(parse_bootstrap("NOTICE BOOTSTRAP PROGRESS=300"), None);
        assert_eq!(parse_bootstrap("nonsense"), None);
    }

    #[test]
    fn the_circuit_of_the_newest_stream_wins() {
        let circuits = lines(&[
            &format!("4 BUILT {PATH} BUILD_FLAGS=NEED_CAPACITY PURPOSE=GENERAL"),
            &format!("9 BUILT {PATH} BUILD_FLAGS=NEED_CAPACITY PURPOSE=CONFLUX_LINKED"),
        ]);
        let streams = lines(&["31 SUCCEEDED 4 example.com:443", "40 SENTCONNECT 9 x:1"]);
        assert_eq!(choose_circuit(&circuits, &streams).unwrap().id, 4);
        assert_eq!(choose_circuit(&circuits, &[]).unwrap().id, 9);
    }

    #[test]
    fn unfinished_internal_and_short_circuits_are_not_shown() {
        let circuits = lines(&[
            &format!("1 EXTENDED {PATH} PURPOSE=GENERAL"),
            &format!("2 BUILT {PATH} BUILD_FLAGS=IS_INTERNAL,NEED_CAPACITY PURPOSE=GENERAL"),
            &format!("3 BUILT {PATH} PURPOSE=MEASURE_TIMEOUT"),
            "5 BUILT $AAAA~one PURPOSE=GENERAL",
            "6 BUILT",
            "",
        ]);
        assert_eq!(choose_circuit(&circuits, &[]), None);
    }

    #[test]
    fn a_relay_address_is_found_in_its_entry() {
        let entry = lines(&[
            "r name AAAA BBBB 2026-12-24 10:00:00 198.51.100.7 443 0",
            "s Exit Fast",
        ]);
        assert_eq!(relay_address(&entry), Some(Ipv4Addr::new(198, 51, 100, 7)));
        assert_eq!(relay_address(&lines(&["s Exit"])), None);
    }
}
