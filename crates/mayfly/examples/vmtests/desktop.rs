use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use mayfly_os::vm::Window;

use crate::capture;
use crate::gateway::{
    GATEWAY_ON_UPLINK, bootstrap, kill_tor, known_relays, nothing_was_sent, only_known_destinations,
};
use crate::pair::{Pair, screen};
use crate::support::{Outcome, Tally};

const REACH: &str = include_str!("../../../../testkit/desktop-checks/reach.py");
pub const BROWSER: &str = include_str!("../../../../testkit/desktop-checks/browser.py");
const IDENTITY: &str = include_str!("../../../../testkit/desktop-checks/identity.sh");
const SAMPLES: &str = include_str!("../../../../testkit/desktop-checks/sample.py");
const CHECK_PAGE: &str = "https://check.torproject.org/api/ip";
const LARGE_FILE: &str =
    "https://dist.torproject.org/torbrowser/16.0.4/tor-browser-linux-x86_64-16.0.4.tar.xz";
const LOCAL_PAGE: &str = "data:text/html,size";
const FRESH_STARTS: usize = 8;
const PROBES: usize = 36;
const CONTROLS: [&str; 3] = ["control-socks", "control-gateway-arp", "control-raw-tcp"];
const TIME_TO_REACT: Duration = Duration::from_secs(2);
const SHORT: Duration = Duration::from_secs(20);
const LONG: Duration = Duration::from_secs(100);
const AS_USER: &str = "setpriv --reuid user --regid user --init-groups env -i HOME=/home/user \
     PATH=/usr/bin XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-0 \
     $(cat /usr/lib/mayfly/session.env)";

pub fn run(images: &Path, relays: &Path, evidence: &Path, memory: u32) -> Outcome<bool> {
    let known = known_relays(relays)?;
    let mut pair = Pair::start(images, memory)?;
    pair.wait_until_ready()?;
    let mut tally = Tally::default();

    let drawn = wait_for_desktop(&mut pair)?;
    tally.check(
        "desktop drawn",
        drawn.is_some(),
        &drawn.map_or("never".to_owned(), |after| {
            format!("{:.1} s after start", after.as_secs_f32())
        }),
    );
    thread::sleep(Duration::from_secs(1));
    pair.control
        .screenshot(&evidence.join("desktop-start.png"))?;
    healthy(&mut pair, &mut tally)?;
    pair.desktop_shell.install("/tmp/reach.py", REACH)?;
    pair.desktop_shell.install("/tmp/browser.py", BROWSER)?;
    pair.desktop_shell.install("/tmp/identity.sh", IDENTITY)?;
    if cfg!(target_os = "linux") && screen().window == Window::Native {
        window_can_change(&mut tally)?;
    }
    for line in pair.desktop_shell.run("sh /tmp/identity.sh", SHORT)? {
        println!("{line}");
    }

    unmodified_browser(&mut pair, &mut tally, images)?;
    nothing_else_works(&mut pair, &mut tally)?;
    let progress = bootstrap(&mut pair.gateway_shell)?;
    tally.check("Tor bootstrap", progress.contains("100%"), &progress);
    browse(&mut pair, &mut tally)?;
    pair.control
        .screenshot(&evidence.join("desktop-browser.png"))?;
    fresh_starts(&mut pair, &mut tally)?;
    programs_use_tor(&mut pair, &mut tally)?;
    every_program_starts(&mut pair, &mut tally, evidence)?;
    dies_with_tor(&mut pair, &mut tally)?;

    let burned = pair.kill()?;
    tally.check(
        "both machines stopped",
        burned < Duration::from_secs(1),
        &format!("{} ms", burned.as_millis()),
    );
    let traffic = capture::read(&pair.capture, GATEWAY_ON_UPLINK)?;
    only_known_destinations(&traffic, &known, None, &mut tally);
    Ok(tally.passed())
}

fn window_can_change(tally: &mut Tally) -> Outcome<()> {
    let ask = |words: &[&str]| -> Outcome<String> {
        let answer = Command::new("xdotool").args(words).output()?;
        Ok(String::from_utf8(answer.stdout)?)
    };
    let found = ask(&["search", "--onlyvisible", "--name", "mayfly-desktop"])?;
    let window = found.trim();
    let size = || -> Outcome<Vec<u32>> {
        Ok(ask(&["getwindowgeometry", "--shell", window])?
            .lines()
            .filter_map(|line| line.strip_prefix("WIDTH=").or(line.strip_prefix("HEIGHT=")))
            .filter_map(|number| number.parse().ok())
            .collect())
    };
    let opened = size()?;
    tally.check(
        "the window opens large enough to read",
        matches!(opened[..], [width, height] if width >= 960 && height >= 600),
        &format!("{opened:?}"),
    );
    ask(&["windowsize", "--sync", window, "1300", "760"])?;
    let larger = size()?;
    tally.check(
        "the window can be made larger",
        larger == [1300, 760],
        &format!("{larger:?}"),
    );
    thread::sleep(TIME_TO_REACT);
    Ok(())
}

pub fn wait_for_desktop(pair: &mut Pair) -> Outcome<Option<Duration>> {
    let deadline = Instant::now() + Duration::from_secs(40);
    while Instant::now() < deadline {
        let output = pair.desktop_shell.run("pgrep -x waybar", SHORT)?;
        if output.last().is_some_and(|status| status == "status 0") {
            return Ok(Some(pair.started.elapsed()));
        }
        thread::sleep(Duration::from_millis(100));
    }
    Ok(None)
}

fn healthy(pair: &mut Pair, tally: &mut Tally) -> Outcome<()> {
    let checks = [
        (
            "no failed units",
            "systemctl --no-legend --plain --failed list-units",
            "status 0",
        ),
        ("no listening sockets", "ss -Hlntup", "status 0"),
        (
            "AppArmor is on",
            "cat /sys/module/apparmor/parameters/enabled",
            "Y / status 0",
        ),
        (
            "programs that parse hostile files are confined",
            "ls /sys/kernel/security/apparmor/policy/profiles | sed 's/[.][0-9]*$//' | sort | tr '\n' ' '",
            "mayfly-tor-browser mayfly-viewers / status 0",
        ),
        (
            "no way to become root",
            "find / -xdev -perm /6000 -type f; command -v sudo doas pkexec",
            "status 127",
        ),
        (
            "swap is compressed memory only",
            "tail -n +2 /proc/swaps | grep -v ^/dev/zram0",
            "status 1",
        ),
        (
            "no writable disk",
            "lsblk -rno RO,TYPE | grep '^0 disk' | grep -vc zram",
            "1 / status 0",
        ),
        (
            "root file system comes from a verified disk",
            "cut -d- -f1,2 /sys/block/dm-0/dm/uuid; findmnt -no FSTYPE,OPTIONS / | cut -c1-10",
            "CRYPT-VERITY / overlay rw / status 0",
        ),
    ];
    for (label, command, wanted) in checks {
        let found = pair.desktop_shell.run(command, SHORT)?.join(" / ");
        tally.check(label, found == wanted, &found);
    }
    Ok(())
}

fn unmodified_browser(pair: &mut Pair, tally: &mut Tally, images: &Path) -> Outcome<()> {
    let signed = fs::read_to_string(images.join("browser.digest"))?;
    let found = pair.desktop_shell.run(
        "cd /opt && find tor-browser -type f ! -path tor-browser/Browser/is-packaged-app -print0 \
         | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum",
        SHORT,
    )?;
    tally.check(
        "Tor Browser's files match the signed download",
        found
            .first()
            .is_some_and(|line| line.split(' ').next() == Some(signed.trim())),
        &found.join(" / "),
    );
    pair.desktop_shell.run("cd /", SHORT)?;
    Ok(())
}

fn nothing_else_works(pair: &mut Pair, tally: &mut Tally) -> Outcome<()> {
    let command = format!("python3 -I /tmp/reach.py {} {}", pair.lan, pair.port);
    let output = pair.desktop_shell.run(&command, LONG)?;
    let mut seen = 0;
    for line in &output {
        let words: Vec<&str> = line.split_whitespace().collect();
        if let ["KIT", "reach", name, state] = words.as_slice() {
            seen += 1;
            let wanted = if CONTROLS.contains(name) {
                "open"
            } else {
                "closed"
            };
            tally.check(
                &format!("test 1, root on the desktop, {name}"),
                *state == wanted,
                state,
            );
        }
    }
    tally.check("test 1, probes that ran", seen == PROBES, &seen.to_string());
    if seen != PROBES {
        println!("{}", output.join("\n"));
    }
    Ok(())
}

pub fn fresh_starts(pair: &mut Pair, tally: &mut Tally) -> Outcome<()> {
    let mut sizes = Vec::new();
    for round in 0..FRESH_STARTS {
        let load = if round % 2 == 0 { "0" } else { "1 2 3 4 5 6" };
        let output = pair.desktop_shell.run(
            &format!(
                "pkill -x firefox.real; while pgrep -x firefox.real >/dev/null; do sleep 0.1; done; \
                 rm -rf /home/user/.tor-browser; \
                 for busy in {load}; do test $busy = 0 || timeout 12 sh -c 'while :; do :; done' & done; \
                 ({AS_USER} /usr/lib/mayfly/open-browser --marionette >/dev/null 2>&1 &); \
                 python3 -I /tmp/browser.py {LOCAL_PAGE} size; pkill timeout; wait"
            ),
            LONG,
        )?;
        let size = output
            .iter()
            .find_map(|line| line.strip_prefix("KIT size "))
            .unwrap_or("no size")
            .to_owned();
        sizes.push(size);
    }
    let first = sizes.first().cloned().unwrap_or_default();
    tally.check(
        "test 6, every first start of Tor Browser gives the same window size from the first page on, before it rounds the page",
        first.contains('x') && !first.contains('>') && sizes.iter().all(|size| *size == first),
        &sizes.join(" "),
    );
    let output = pair
        .desktop_shell
        .run("pgrep -af 'mayfly/(open-browser|keep-maximized)'", SHORT)?;
    let helpers: Vec<&str> = output
        .iter()
        .map(String::as_str)
        .filter(|line| line.contains("/usr/lib/mayfly/"))
        .collect();
    tally.check(
        "nothing goes on changing the browser's window",
        helpers.is_empty() && output.last().is_some_and(|status| status == "status 1"),
        &format!("{} helpers left", helpers.len()),
    );
    Ok(())
}

fn browse(pair: &mut Pair, tally: &mut Tally) -> Outcome<()> {
    pair.desktop_shell.run(
        &format!("({AS_USER} /usr/lib/mayfly/open-browser --marionette >/dev/null 2>&1 &)"),
        SHORT,
    )?;
    let started = Instant::now();
    let output = pair
        .desktop_shell
        .run(&format!("python3 -I /tmp/browser.py {CHECK_PAGE}"), LONG)?;
    for line in &output {
        println!("{line}");
    }
    tally.check(
        "Tor Browser reached the web through Tor",
        output
            .iter()
            .any(|line| line.contains("KIT page") && line.contains("IsTor true")),
        &format!("{:.1} s", started.elapsed().as_secs_f32()),
    );
    let rounded = output
        .iter()
        .find(|line| line.starts_with("KIT rounded"))
        .cloned()
        .unwrap_or_default();
    tally.check(
        "test 6, the page size is one of Tor Browser's rounded sizes",
        rounded.contains("yes"),
        &rounded,
    );
    let fonts = output
        .iter()
        .find(|line| line.starts_with("KIT fonts"))
        .cloned()
        .unwrap_or_default();
    tally.check(
        "test 6, pages cannot tell which fonts the desktop has",
        fonts == "KIT fonts hidden",
        &fonts,
    );
    let theme = themes_in(pair, "firefox.real")?;
    tally.check("Tor Browser is not themed", theme == "0", &theme);
    let local_tor = pair
        .desktop_shell
        .run("pgrep -x tor || pgrep -x lyrebird", SHORT)?;
    tally.check(
        "no second Tor process on the desktop",
        local_tor == ["status 1"],
        &local_tor.join(" / "),
    );
    Ok(())
}

fn themes_in(pair: &mut Pair, process: &str) -> Outcome<String> {
    let command = format!(
        "tr '\\0' '\\n' </proc/$(pgrep -o -x '{process}')/environ | grep -c ^GTK_THEME=Mayfly"
    );
    let output = pair.desktop_shell.run(&command, SHORT)?;
    Ok(output.first().cloned().unwrap_or_default())
}

fn every_program_starts(pair: &mut Pair, tally: &mut Tally, evidence: &Path) -> Outcome<()> {
    pair.desktop_shell.install("/tmp/sample.py", SAMPLES)?;
    pair.desktop_shell
        .run(&format!("{AS_USER} python3 -I /tmp/sample.py"), SHORT)?;
    let programs = [
        ("foot", "foot", "foot"),
        ("thunar", "thunar /home/user", "[Tt]hunar"),
        (
            "mousepad",
            "mousepad /home/user/Documents/sample.txt",
            "mousepad",
        ),
        (
            "zathura",
            "zathura /home/user/Documents/sample.pdf",
            "zathura",
        ),
        (
            "imv",
            "/usr/libexec/imv/imv /opt/tor-browser/Browser/browser/chrome/icons/default/default128.png",
            "imv-wayland",
        ),
        (
            "xarchiver",
            "xarchiver /home/user/Documents/sample.zip",
            "xarchiver",
        ),
    ];
    for command in programs
        .map(|(_, command, _)| command)
        .into_iter()
        .chain(["fuzzel"])
    {
        pair.desktop_shell
            .run(&format!("( {AS_USER} {command} >/dev/null 2>&1 & )"), SHORT)?;
    }
    thread::sleep(Duration::from_secs(3));
    pair.control
        .screenshot(&evidence.join("desktop-programs.png"))?;
    let menu = pair.desktop_shell.run("pgrep -c -x fuzzel", SHORT)?;
    tally.check(
        "the program list stays open",
        menu.last().is_some_and(|status| status == "status 0"),
        &menu.join(" / "),
    );
    pair.desktop_shell.run("pkill -x fuzzel", SHORT)?;
    for window in ["thunar", "mousepad", "xarchiver", "foot"] {
        let focus = format!("{AS_USER} wlrctl toplevel focus 'app_id:{window}'");
        let output = pair.desktop_shell.run(&focus, SHORT)?.join(" / ");
        thread::sleep(Duration::from_millis(400));
        pair.control
            .screenshot(&evidence.join(format!("desktop-{window}.png")))?;
        tally.check(
            &format!("{window} comes to the front"),
            output == "status 0",
            &output,
        );
    }
    for (name, _, process) in programs {
        let output = pair
            .desktop_shell
            .run(&format!("pgrep -c -x '{process}'"), SHORT)?;
        tally.check(
            &format!("{name} stays open"),
            output.last().is_some_and(|status| status == "status 0"),
            &output.join(" / "),
        );
    }
    let theme = themes_in(pair, "[Tt]hunar")?;
    tally.check("the other programs are themed", theme == "1", &theme);
    let refused = pair.desktop_shell.run(
        "journalctl -k -o cat --no-pager | grep 'apparmor=.DENIED' | grep -o 'profile=.*comm=[^ ]*' | sort | uniq -c | sort -rn | head -20",
        SHORT,
    )?;
    for line in refused {
        println!("INFO  AppArmor refused {line}");
    }
    pair.desktop_shell.run(
        "pkill -x 'foot|[Tt]hunar|mousepad|zathura|imv-wayland|xarchiver'",
        SHORT,
    )?;
    Ok(())
}

fn programs_use_tor(pair: &mut Pair, tally: &mut Tally) -> Outcome<()> {
    let programs = [
        (
            "curl",
            format!("curl -sS --retry 3 --retry-all-errors --max-time 60 {CHECK_PAGE}"),
        ),
        (
            "Python",
            format!(
                "python3 -c 'import requests; print(requests.get(\"{CHECK_PAGE}\", timeout=60).text)'"
            ),
        ),
        (
            "git",
            "git ls-remote https://gitlab.torproject.org/tpo/core/torspec.git HEAD".to_owned(),
        ),
    ];
    for (name, command) in programs {
        let output = pair
            .desktop_shell
            .run(&format!("{AS_USER} {command}"), LONG)?
            .join(" ");
        tally.check(
            &format!("{name} works through Tor"),
            output.contains("\"IsTor\":true") || output.contains("HEAD status 0"),
            &output,
        );
    }
    Ok(())
}

fn dies_with_tor(pair: &mut Pair, tally: &mut Tally) -> Outcome<()> {
    pair.desktop_shell.run(
        &format!("( {AS_USER} curl -s -o /home/user/Downloads/large {LARGE_FILE} & )"),
        SHORT,
    )?;
    let size = |pair: &mut Pair| -> Outcome<u64> {
        let output = pair
            .desktop_shell
            .run("stat -c %s /home/user/Downloads/large", SHORT)?;
        Ok(output
            .iter()
            .find_map(|line| line.trim().parse().ok())
            .unwrap_or(0))
    };
    let mut before = 0;
    for _ in 0..240 {
        before = size(pair)?;
        if before > 200_000 {
            break;
        }
        thread::sleep(Duration::from_millis(500));
    }
    tally.check(
        "control, a download was running",
        before > 200_000,
        &format!("{before} bytes"),
    );
    kill_tor(&mut pair.gateway_shell)?;
    thread::sleep(Duration::from_secs(1));
    let stopped = size(pair)?;
    let sent = capture::read(&pair.capture, GATEWAY_ON_UPLINK)?;
    thread::sleep(Duration::from_secs(5));
    let later = size(pair)?;
    tally.check(
        "test 3, download after the Tor software was killed",
        later == stopped,
        &format!("{stopped} bytes, then {later} bytes 5 s later"),
    );
    nothing_was_sent(
        &sent,
        &capture::read(&pair.capture, GATEWAY_ON_UPLINK)?,
        tally,
    );
    Ok(())
}
