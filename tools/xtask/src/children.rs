use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use anyhow::{Context, anyhow};

const POLL: Duration = Duration::from_millis(2);
const LAST_WORDS: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, Default)]
pub struct Cancel {
    flags: Vec<Arc<AtomicBool>>,
    grouped: bool,
}

impl Cancel {
    pub fn never() -> Cancel {
        Cancel::default()
    }

    pub fn new() -> Cancel {
        Cancel {
            flags: vec![Arc::default()],
            grouped: true,
        }
    }

    pub fn child(&self) -> Cancel {
        let mut child = self.clone();
        child.flags.push(Arc::default());
        child
    }

    pub fn cancel(&self) {
        if let Some(own) = self.flags.last() {
            own.store(true, Ordering::SeqCst);
        }
    }

    pub fn cancelled(&self) -> bool {
        self.flags.iter().any(|flag| flag.load(Ordering::SeqCst))
    }

    pub fn check(&self) -> Result<(), Stopped> {
        if self.cancelled() {
            return Err(Stopped::Cancelled);
        }
        Ok(())
    }
}

#[derive(Debug)]
pub enum Stopped {
    Cancelled,
    Failed(anyhow::Error),
}

impl From<anyhow::Error> for Stopped {
    fn from(error: anyhow::Error) -> Stopped {
        Stopped::Failed(error)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stderr {
    Shown,
    Captured,
}

pub fn output(command: &mut Command, cancel: &Cancel, stderr: Stderr) -> Result<Output, Stopped> {
    output_with_input(command, None, cancel, stderr)
}

pub fn output_with_input(
    command: &mut Command,
    input: Option<&[u8]>,
    cancel: &Cancel,
    stderr: Stderr,
) -> Result<Output, Stopped> {
    cancel.check()?;
    command
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(match stderr {
            Stderr::Shown => Stdio::inherit(),
            Stderr::Captured => Stdio::piped(),
        });
    if cancel.grouped {
        own_group(command);
    }
    let mut child = command
        .spawn()
        .with_context(|| format!("impossible de lancer {:?}", command.get_program()))?;
    if let (Some(mut pipe), Some(input)) = (child.stdin.take(), input.map(<[u8]>::to_vec)) {
        thread::spawn(move || pipe.write_all(&input));
    }
    let stdout = child.stdout.take().map(drain);
    let errors = child.stderr.take().map(drain);
    let status = wait(&mut child, [&stdout, &errors], cancel)?;
    let collect = |reader: Option<JoinHandle<Vec<u8>>>| {
        reader.map_or_else(
            || Ok(Vec::new()),
            |reader| reader.join().map_err(|_| anyhow!("sortie illisible")),
        )
    };
    Ok(Output {
        status,
        stdout: collect(stdout)?,
        stderr: collect(errors)?,
    })
}

pub struct Bounded {
    pub output: Output,
    pub overdue: bool,
}

struct Collected {
    content: Arc<Mutex<Vec<u8>>>,
    reader: JoinHandle<()>,
}

impl Collected {
    fn of(mut pipe: impl Read + Send + 'static) -> Collected {
        let content = Arc::new(Mutex::new(Vec::new()));
        let shared = Arc::clone(&content);
        let reader = thread::spawn(move || {
            let mut chunk = [0; 8192];
            while let Ok(length @ 1..) = pipe.read(&mut chunk) {
                shared
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .extend_from_slice(&chunk[..length]);
            }
        });
        Collected { content, reader }
    }

    fn so_far(&self) -> Vec<u8> {
        self.content
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

pub fn output_within(
    command: &mut Command,
    cancel: &Cancel,
    longest: Duration,
) -> Result<Bounded, Stopped> {
    cancel.check()?;
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if cancel.grouped {
        own_group(command);
    }
    let start = Instant::now();
    let mut child = command
        .spawn()
        .with_context(|| format!("impossible de lancer {:?}", command.get_program()))?;
    let stdout = Collected::of(child.stdout.take().context("sortie illisible")?);
    let errors = Collected::of(child.stderr.take().context("sortie illisible")?);
    let mut ended = None;
    let (status, overdue) = loop {
        if ended.is_none() {
            ended = child.try_wait().context("attente d'un processus")?;
        }
        if let Some(status) = ended
            && stdout.reader.is_finished()
            && errors.reader.is_finished()
        {
            break (status, false);
        }
        if cancel.cancelled() {
            stop(&mut child, cancel);
            let _ = child.wait();
            return Err(Stopped::Cancelled);
        }
        if start.elapsed() >= longest {
            stop(&mut child, cancel);
            let status = child.wait().context("attente d'un processus")?;
            thread::sleep(LAST_WORDS);
            break (status, true);
        }
        thread::sleep(POLL);
    };
    Ok(Bounded {
        output: Output {
            status,
            stdout: stdout.so_far(),
            stderr: errors.so_far(),
        },
        overdue,
    })
}

pub fn lines(
    command: &mut Command,
    cancel: &Cancel,
    stderr: Stderr,
    mut read: impl FnMut(&str),
) -> Result<Output, Stopped> {
    cancel.check()?;
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(match stderr {
            Stderr::Shown => Stdio::inherit(),
            Stderr::Captured => Stdio::piped(),
        });
    if cancel.grouped {
        own_group(command);
    }
    let mut child = command
        .spawn()
        .with_context(|| format!("impossible de lancer {:?}", command.get_program()))?;
    let errors = child.stderr.take().map(drain);
    let stdout = child.stdout.take().context("sortie illisible")?;
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(stdout).split(b'\n') {
            let Ok(line) = line else {
                break;
            };
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    loop {
        if cancel.cancelled() {
            stop(&mut child, cancel);
            let _ = child.wait();
            return Err(Stopped::Cancelled);
        }
        match receiver.recv_timeout(POLL) {
            Ok(line) => read(&String::from_utf8_lossy(&line)),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    let status = wait(&mut child, [&None, &errors], cancel)?;
    let errors = errors.map_or_else(
        || Ok(Vec::new()),
        |reader| reader.join().map_err(|_| anyhow!("sortie illisible")),
    )?;
    Ok(Output {
        status,
        stdout: Vec::new(),
        stderr: errors,
    })
}

fn drain(mut pipe: impl Read + Send + 'static) -> JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut content = Vec::new();
        let _ = pipe.read_to_end(&mut content);
        content
    })
}

fn wait(
    child: &mut Child,
    readers: [&Option<JoinHandle<Vec<u8>>>; 2],
    cancel: &Cancel,
) -> Result<ExitStatus, Stopped> {
    if cancel.flags.is_empty() {
        return Ok(child.wait().context("attente d'un processus")?);
    }
    let mut ended = None;
    loop {
        if ended.is_none() {
            ended = child.try_wait().context("attente d'un processus")?;
        }
        let read = readers
            .iter()
            .all(|reader| reader.as_ref().is_none_or(JoinHandle::is_finished));
        if let Some(status) = ended
            && read
        {
            return Ok(status);
        }
        if cancel.cancelled() {
            stop(child, cancel);
            let _ = child.wait();
            return Err(Stopped::Cancelled);
        }
        thread::sleep(POLL);
    }
}

fn stop(child: &mut Child, cancel: &Cancel) {
    if cancel.grouped {
        kill(child);
    } else {
        let _ = child.kill();
    }
}

#[cfg(unix)]
fn own_group(command: &mut Command) {
    std::os::unix::process::CommandExt::process_group(command, 0);
}

#[cfg(not(unix))]
fn own_group(_command: &mut Command) {}

#[cfg(unix)]
fn kill(child: &mut Child) {
    use rustix::process::{Pid, Signal, kill_process_group};

    let _ = kill_process_group(Pid::from_child(child), Signal::KILL);
}

#[cfg(windows)]
fn kill(child: &mut Child) {
    let whole_tree = Command::new("taskkill")
        .args(["/T", "/F", "/PID"])
        .arg(child.id().to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if !whole_tree {
        let _ = child.kill();
    }
}

#[cfg(not(any(unix, windows)))]
fn kill(child: &mut Child) {
    let _ = child.kill();
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::time::Instant;

    use super::*;

    fn shell(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        command
    }

    #[cfg(target_os = "linux")]
    fn alive(pid: &str) -> bool {
        fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| !stat.contains(") Z "))
    }

    #[test]
    fn outputs_and_input_are_carried() {
        for cancel in [Cancel::never(), Cancel::new()] {
            let found = output_with_input(
                &mut shell("cat; echo erreur >&2"),
                Some(b"entree"),
                &cancel,
                Stderr::Captured,
            )
            .unwrap();
            assert!(found.status.success());
            assert_eq!(found.stdout, b"entree");
            assert_eq!(found.stderr, b"erreur\n");
        }
    }

    #[test]
    fn a_child_is_cancelled_with_its_parent_but_not_the_reverse() {
        let parent = Cancel::new();
        let child = parent.child();
        child.cancel();
        assert!(child.cancelled() && !parent.cancelled());
        let other = parent.child();
        parent.cancel();
        assert!(other.cancelled());
        let lone = Cancel::never().child();
        lone.cancel();
        assert!(lone.cancelled() && !lone.grouped);
    }

    #[test]
    fn a_process_past_its_time_is_killed_and_what_it_said_is_kept() {
        for cancel in [Cancel::never(), Cancel::new()] {
            let start = Instant::now();
            let found = output_within(
                &mut shell("echo debut; exec sleep 30"),
                &cancel,
                Duration::from_millis(200),
            )
            .unwrap();
            assert!(found.overdue);
            assert_eq!(found.output.stdout, b"debut\n");
            assert!(start.elapsed() < Duration::from_secs(5));
        }
        let quick = output_within(
            &mut shell("echo fin"),
            &Cancel::never(),
            Duration::from_secs(9),
        );
        assert!(!quick.unwrap().overdue);
    }

    #[test]
    fn lines_arrive_while_the_process_still_runs() {
        let file = std::env::temp_dir().join(format!("xtask-lines-{}", std::process::id()));
        let _ = fs::remove_file(&file);
        let script = format!(
            "echo un; for i in $(seq 500); do [ -f {0} ] && break; sleep 0.01; done; [ -f {0} ] && echo vu",
            file.display()
        );
        for cancel in [Cancel::never(), Cancel::new()] {
            let mut found = Vec::new();
            let output = lines(&mut shell(&script), &cancel, Stderr::Captured, |line| {
                found.push(line.to_string());
                fs::write(&file, "").unwrap();
            })
            .unwrap();
            assert!(output.status.success());
            assert_eq!(found, ["un", "vu"]);
            fs::remove_file(&file).unwrap();
        }
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn cancelling_also_kills_the_grandchild() {
        let file = std::env::temp_dir().join(format!("xtask-children-{}", std::process::id()));
        let _ = fs::remove_file(&file);
        let cancel = Cancel::new();
        let script = format!("sleep 30 & echo $! > {}; wait", file.display());
        let start = Instant::now();
        let grandchild = thread::scope(|scope| {
            let watcher = scope.spawn(|| {
                loop {
                    let pid = fs::read_to_string(&file).unwrap_or_default();
                    if pid.ends_with('\n') {
                        cancel.cancel();
                        return pid.trim().to_string();
                    }
                    thread::sleep(POLL);
                }
            });
            let stopped = output(&mut shell(&script), &cancel, Stderr::Captured);
            assert!(matches!(stopped, Err(Stopped::Cancelled)));
            watcher.join().unwrap()
        });
        while alive(&grandchild) && start.elapsed() < Duration::from_secs(5) {
            thread::sleep(POLL);
        }
        assert!(!alive(&grandchild), "{grandchild} vit encore");
        fs::remove_file(&file).unwrap();
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use std::fs;

    use super::*;

    #[test]
    fn cancelling_also_kills_the_grandchild() {
        let folder = std::env::temp_dir().join(format!("xtask-children-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join("parent.cmd"),
            "start /B cmd /C late.cmd\r\necho x> started\r\nping -n 30 127.0.0.1 >nul\r\n",
        )
        .unwrap();
        fs::write(
            folder.join("late.cmd"),
            "ping -n 4 127.0.0.1 >nul\r\necho x> late\r\n",
        )
        .unwrap();
        let cancel = Cancel::new();
        thread::scope(|scope| {
            scope.spawn(|| {
                while !folder.join("started").exists() {
                    thread::sleep(POLL);
                }
                cancel.cancel();
            });
            let stopped = output(
                Command::new("cmd")
                    .args(["/C", "parent.cmd"])
                    .current_dir(&folder),
                &cancel,
                Stderr::Captured,
            );
            assert!(matches!(stopped, Err(Stopped::Cancelled)));
        });
        thread::sleep(Duration::from_secs(6));
        assert!(!folder.join("late").exists());
        let _ = fs::remove_dir_all(&folder);
    }
}
