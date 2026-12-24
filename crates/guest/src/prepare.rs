use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use mayfly_channel::bridges::{self, Bridge, Transport};
use serde::Deserialize;

const CREDENTIAL: &str = "mayfly.bridges";
const BUILT_IN_LIST: &str = "/usr/lib/mayfly/tor/pluggable_transports/pt_config.json";
const SETTINGS: &str = "/run/mayfly/torrc";
const NFT: &str = "/usr/sbin/nft";

pub fn run() -> Result<(), Box<dyn Error>> {
    let bridges = requested()?;
    fs::write(SETTINGS, settings(&bridges))?;
    let rules = firewall_rules(&bridges);
    if !rules.is_empty() {
        load(&rules)?;
    }
    Ok(())
}

fn requested() -> Result<Vec<Bridge>, Box<dyn Error>> {
    let Some(directory) = env::var_os("CREDENTIALS_DIRECTORY") else {
        return Ok(Vec::new());
    };
    let text = match fs::read_to_string(Path::new(&directory).join(CREDENTIAL)) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let text = text.trim();
    match text.strip_prefix("built-in ") {
        Some(name) => built_in(&fs::read_to_string(BUILT_IN_LIST)?, name),
        None => Ok(bridges::parse(text)?),
    }
}

#[derive(Deserialize)]
struct BuiltIn {
    bridges: BTreeMap<String, Vec<String>>,
}

fn built_in(list: &str, name: &str) -> Result<Vec<Bridge>, Box<dyn Error>> {
    let mut list: BuiltIn = serde_json::from_str(list)?;
    let lines = list
        .bridges
        .remove(name)
        .ok_or_else(|| format!("this release has no built-in {name} bridges"))?;
    Ok(bridges::parse(&lines.join("\n"))?)
}

fn settings(bridges: &[Bridge]) -> String {
    if bridges.is_empty() {
        return "UseBridges 0\n".to_owned();
    }
    let plugins: BTreeSet<&str> = bridges
        .iter()
        .filter_map(|bridge| bridge.transport.plugin())
        .collect();
    let mut text = "UseBridges 1\n".to_owned();
    for plugin in plugins {
        text.push_str(&format!("ClientTransportPlugin {plugin}\n"));
    }
    for bridge in bridges {
        text.push_str(&format!("Bridge {bridge}\n"));
    }
    text
}

fn firewall_rules(bridges: &[Bridge]) -> String {
    let any = |test: fn(Transport) -> bool| bridges.iter().any(|bridge| test(bridge.transport));
    let mut rules = String::new();
    if any(Transport::needs_names) {
        rules.push_str("add rule inet mayfly transport ip daddr 10.0.2.3 udp dport 53 accept\n");
        rules.push_str("add rule inet mayfly transport ip daddr 10.0.2.3 tcp dport 53 accept\n");
    }
    if any(Transport::needs_datagrams) {
        rules.push_str(
            "add rule inet mayfly transport ip daddr != @never_reached meta l4proto udp accept\n",
        );
    }
    rules
}

fn load(rules: &str) -> Result<(), Box<dyn Error>> {
    let mut child = Command::new(NFT)
        .args(["-f", "-"])
        .stdin(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("the firewall tool has no input")?
        .write_all(rules.as_bytes())?;
    if child.wait()?.success() {
        Ok(())
    } else {
        Err("the firewall rules for this bridge were refused".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_direct_connection_opens_nothing_extra() {
        assert_eq!(settings(&[]), "UseBridges 0\n");
        assert_eq!(firewall_rules(&[]), "");
    }

    #[test]
    fn obfs4_opens_nothing_extra_and_names_its_plugin_once() {
        let bridges = bridges::parse("obfs4 1.2.3.4:5 cert=a\nobfs4 1.2.3.5:6 cert=b").unwrap();
        let text = settings(&bridges);
        assert_eq!(text.matches("ClientTransportPlugin").count(), 1);
        assert_eq!(text.matches("\nBridge obfs4").count(), 2);
        assert_eq!(firewall_rules(&bridges), "");
    }

    #[test]
    fn webtunnel_may_look_up_names_but_not_send_other_datagrams() {
        let bridges = bridges::parse("webtunnel 192.0.2.3:1 url=https://example.com/x").unwrap();
        let rules = firewall_rules(&bridges);
        assert!(rules.contains("10.0.2.3 udp dport 53"));
        assert!(!rules.contains("l4proto udp"));
    }

    #[test]
    fn snowflake_may_send_datagrams_but_never_to_private_ranges() {
        let bridges = bridges::parse("snowflake 192.0.2.3:80 url=https://example.com/").unwrap();
        assert!(firewall_rules(&bridges).contains("!= @never_reached meta l4proto udp"));
    }

    #[test]
    fn built_in_names_come_from_the_signed_bundle() {
        let list =
            r#"{"recommendedDefault":"obfs4","bridges":{"obfs4":["obfs4 1.2.3.4:5 cert=a"]}}"#;
        assert_eq!(built_in(list, "obfs4").unwrap().len(), 1);
        assert!(built_in(list, "meek").is_err());
        assert!(built_in("[]", "obfs4").is_err());
    }
}
