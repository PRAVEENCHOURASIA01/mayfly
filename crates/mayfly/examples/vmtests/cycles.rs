use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use rustix::process::Signal;

use crate::program::{Program, Running, gone, machines};
use crate::support::{Outcome, Tally};

const BOOT_LIMIT: Duration = Duration::from_secs(40);
const SHORT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug)]
enum Way {
    Burn,
    Interrupt,
    Terminate,
    BurnWhileStarting,
    Kill,
}

const WAYS: [Way; 5] = [
    Way::Burn,
    Way::Interrupt,
    Way::Terminate,
    Way::BurnWhileStarting,
    Way::Kill,
];

#[derive(Debug)]
struct Cycle {
    number: usize,
    way: Way,
    folder: PathBuf,
    machines_gone: Option<Duration>,
    folder_gone: bool,
}

pub fn run(total: usize, key: &Path, homes: &[&str]) -> Outcome<bool> {
    let before = session_folders()?;
    let next = AtomicUsize::new(0);
    let started = Instant::now();
    let lanes: Vec<Result<Vec<Cycle>, String>> = thread::scope(|scope| {
        let lanes: Vec<_> = homes
            .iter()
            .map(|home| {
                scope.spawn(|| lane(Path::new(home), key, &next, total).map_err(|e| e.to_string()))
            })
            .collect();
        lanes
            .into_iter()
            .map(|lane| {
                lane.join()
                    .unwrap_or_else(|_| Err("a lane panicked".to_owned()))
            })
            .collect()
    });
    let took = started.elapsed();

    let mut tally = Tally::default();
    let mut cycles = Vec::new();
    for lane in lanes {
        match lane {
            Ok(done) => cycles.extend(done),
            Err(error) => tally.check("a lane finished", false, &error),
        }
    }
    cycles.sort_by_key(|cycle| cycle.number);
    for way in WAYS {
        let of_way: Vec<_> = cycles
            .iter()
            .filter(|cycle| cycle.way as usize == way as usize)
            .collect();
        let slowest = of_way
            .iter()
            .map(|cycle| {
                cycle
                    .machines_gone
                    .map_or(u128::MAX, |took| took.as_millis())
            })
            .max();
        let good = of_way
            .iter()
            .all(|cycle| cycle.machines_gone.is_some() && cycle.folder_gone);
        tally.check(
            &format!("{way:?}"),
            good && !of_way.is_empty(),
            &format!(
                "{} cycles, all machines gone at most {} ms later",
                of_way.len(),
                slowest.unwrap_or(0)
            ),
        );
    }
    tally.check(
        "all cycles ran",
        cycles.len() == total,
        &format!("{} in {} s", cycles.len(), took.as_secs()),
    );

    let mut left = Vec::new();
    for cycle in &cycles {
        left.extend(machines(&cycle.folder)?);
    }
    tally.check("no process is left", left.is_empty(), &format!("{left:?}"));
    let after: Vec<_> = session_folders()?.difference(&before).cloned().collect();
    tally.check(
        "no socket or session folder is left",
        after.is_empty(),
        &format!("{after:?}"),
    );
    for home in homes {
        let extra: Vec<_> = names(Path::new(home))?
            .into_iter()
            .filter(|name| !["images", "history", "session.lock", "work"].contains(&name.as_str()))
            .collect();
        tally.check(
            "no other file is left in the data folder",
            extra.is_empty(),
            &format!("{extra:?}"),
        );
    }
    Ok(tally.passed())
}

fn lane(home: &Path, key: &Path, next: &AtomicUsize, total: usize) -> Outcome<Vec<Cycle>> {
    let program = Program::new(home, key)?;
    let mut done: Vec<Cycle> = Vec::new();
    loop {
        let number = next.fetch_add(1, Ordering::AcqRel);
        if number >= total {
            break;
        }
        let way = WAYS[number % WAYS.len()];
        let mut session = program.up(&[])?;
        let wanted = match way {
            Way::BurnWhileStarting => "Desktop: started",
            _ => "Desktop: ready",
        };
        session.wait_for(wanted, BOOT_LIMIT)?;
        if let Some(previous) = done.last_mut()
            && matches!(previous.way, Way::Kill)
        {
            previous.folder_gone = !previous.folder.exists();
        }
        let folder = session.folder()?;
        stop(&program, &session, way)?;
        let machines_gone = gone(&folder, SHORT)?;
        session.finish(SHORT)?;
        done.push(Cycle {
            number,
            way,
            folder_gone: !folder.exists(),
            folder,
            machines_gone,
        });
    }
    let mut last = program.up(&[])?;
    last.wait_for("Gateway: started", BOOT_LIMIT)?;
    program.run(&["burn"])?;
    last.finish(SHORT)?;
    if let Some(cycle) = done.last_mut() {
        cycle.folder_gone = !cycle.folder.exists();
    }
    Ok(done)
}

fn stop(program: &Program, session: &Running, way: Way) -> Outcome<()> {
    match way {
        Way::Burn | Way::BurnWhileStarting => {
            let burned = program.run(&["burn"])?;
            if burned.code != Some(0) {
                return Err(burned.summary().into());
            }
            Ok(())
        }
        Way::Interrupt => {
            session.signal(Signal::INT)?;
            thread::sleep(Duration::from_millis(100));
            session.signal(Signal::INT)
        }
        Way::Terminate => session.signal(Signal::TERM),
        Way::Kill => session.signal(Signal::KILL),
    }
}

fn session_folders() -> Outcome<BTreeSet<String>> {
    let parent = env::var_os("XDG_RUNTIME_DIR")
        .filter(|_| cfg!(target_os = "linux"))
        .map_or_else(env::temp_dir, PathBuf::from);
    Ok(names(&parent)?
        .into_iter()
        .filter(|name| name.starts_with("mayfly-"))
        .collect())
}

fn names(folder: &Path) -> Outcome<Vec<String>> {
    Ok(fs::read_dir(folder)?
        .map_while(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect())
}
