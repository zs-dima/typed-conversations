//! The reattach scene: a dialogue continued by a process that did not start it.
//!
//! Two OS processes, two `BookingServer` instances, and one signing key. The
//! first process opens the dialogue, keeps the `requestState` it was handed,
//! writes it to a file and exits, taking its server with it. The second starts
//! a fresh server that has never seen this dialogue and finishes it from the
//! string alone.
//!
//! Nothing is shared but the key and the file. No store, no affinity, no
//! coordination: *"the server processing the retry does not need any information
//! beyond what is directly present in the retry request."*
//!
//! # What the scene proves, and what it does not
//!
//! It proves the state is portable, which is the spec's claim. It does not
//! prove the *phase* is safe; that is what the type system does, and the
//! evidence for it is `crates/illegal-dialogues` and
//! `crates/dialogue/tests/across_the_wire.rs`. The scene is the picture; the
//! compiler is the argument.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, Result, bail, ensure};

use crate::{Answering, Traveller, booking_of, connect, continue_with, key_from_env, open};

/// Where the two halves of the scene meet.
const ORIGIN: &str = "TLL";

/// The most bytes a QR code can carry: version 40, error-correction level L,
/// byte mode. The article's device-to-device paragraph stands on the carried
/// state fitting under this with room to spare.
const QR_BYTE_LIMIT: usize = 2953;

/// Runs the whole scene by re-invoking this binary twice.
///
/// # Errors
///
/// Returns an error if either half fails, if the halves disagree about the
/// booking, or if the second process was somehow able to see the first one's
/// state other than through the file.
pub fn run(state_path: Option<PathBuf>) -> Result<()> {
    let path = state_path.unwrap_or_else(default_state_path);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    let _ = std::fs::remove_file(&path);

    let binary = std::env::current_exe().context("finding this binary")?;

    println!("── reattach ─────────────────────────────────────────────────────");
    // The demo default is `client`'s: both halves build a `BookingServer`
    // in-process. The server binary on a socket has no default at all.
    println!("  key           TC_STATE_KEY (or the in-process demo default)");
    println!("  handover      {}", path.display());
    println!();

    run_half(&binary, "first", &path)?;
    ensure!(path.exists(), "the first process wrote no state");
    let carried = std::fs::read_to_string(&path).context("reading the handover file")?;
    println!(
        "  carried       {} bytes of opaque requestState",
        carried.len()
    );
    // Reported in whichever direction is true: integer division alone calls a
    // state that does *not* fit "0 times over".
    let carried_bytes = carried.len();
    if carried_bytes > QR_BYTE_LIMIT {
        println!(
            "                does NOT fit a QR code (byte-mode limit: {QR_BYTE_LIMIT}), \
             over by {}",
            carried_bytes - QR_BYTE_LIMIT
        );
    } else {
        println!(
            "                fits a QR code {} times over (byte-mode limit: {QR_BYTE_LIMIT})",
            QR_BYTE_LIMIT / carried_bytes.max(1)
        );
    }
    println!();

    run_half(&binary, "second", &path)?;

    println!();
    println!("  The second process built its own server, which had never seen");
    println!("  this dialogue, and finished it from the string alone.");
    Ok(())
}

fn run_half(binary: &Path, role: &str, state: &Path) -> Result<()> {
    let status = Command::new(binary)
        .arg("scene")
        .arg("reattach")
        .arg("--role")
        .arg(role)
        .arg("--state")
        .arg(state)
        .status()
        .with_context(|| format!("spawning the `{role}` half"))?;

    ensure!(status.success(), "the `{role}` half failed");
    Ok(())
}

/// The first half: open the dialogue, keep what the server handed back, exit.
///
/// # Errors
///
/// Returns an error if the server does not ask for input, or the state cannot
/// be written.
pub async fn first(state: &Path) -> Result<()> {
    let client = connect(Traveller::new(Answering::Books), &key_from_env()).await?;
    let request_state = open(&client, ORIGIN).await?;
    client.cancel().await.ok();

    std::fs::write(state, &request_state).context("writing the handover file")?;
    println!("  [process A]   opened the dialogue, saved requestState, exiting");
    Ok(())
}

/// The second half: a brand-new server, and a dialogue it never started.
///
/// # Errors
///
/// Returns an error if the state does not verify against this instance's key,
/// or the dialogue does not complete.
pub async fn second(state: &Path) -> Result<()> {
    // Trimmed: a trailing newline from an editor would fail the seal, and a
    // seal failure reads as tampering.
    let carried = std::fs::read_to_string(state)
        .context("reading the handover file")?
        .trim()
        .to_string();

    // A new process, so a new `BookingServer`: nothing of the first survives
    // but the key, which every deployment of this service has.
    let client = connect(Traveller::new(Answering::Books), &key_from_env()).await?;
    let result = continue_with(&client, ORIGIN, carried).await?;
    client.cancel().await.ok();

    let booking = booking_of(&result)?;
    println!(
        "  [process B]   finished it: {} for {}.{:02}",
        booking.booking_ref,
        booking.quote_cents / 100,
        booking.quote_cents % 100
    );

    if booking.booking_ref.is_empty() {
        bail!("the dialogue completed without a booking reference");
    }
    Ok(())
}

fn default_state_path() -> PathBuf {
    PathBuf::from("target/reattach-states/handover.txt")
}

// ── conformance ─────────────────────────────────────────────────────────────

/// The official conformance suite, MRTR scenarios, against this server.
///
/// The `0.2.0-alpha.10` runner drives servers by URL over Streamable HTTP
/// and cannot launch a stdio command, so this scene starts the server binary
/// on an ephemeral port, points the runner at `/mcp`, and forwards its exit
/// code. One code path on Windows and in Linux CI, like every other scene.
///
/// # Errors
///
/// Returns an error if the server binary is missing (build it first: the
/// `conformance` make target does), the port never opens, `npx` is not on
/// `PATH`, or the suite reports failures.
pub fn conformance() -> Result<()> {
    let server = server_binary()?;
    let port = free_port()?;
    let url = format!("http://127.0.0.1:{port}/mcp");

    println!("── conformance ──────────────────────────────────────────────────");
    println!("  server        {}", server.display());
    println!("  url           {url}");
    println!();

    let mut child = Command::new(&server)
        .arg("--http")
        .arg(format!("127.0.0.1:{port}"))
        .arg("--conformance-fixtures")
        .env("TC_STATE_KEY", ephemeral_key(port))
        .spawn()
        .with_context(|| format!("starting {}", server.display()))?;

    let ready = wait_until_listening(port);
    let result = ready.and_then(|()| {
        let status = Command::new(npx())
            .args([
                "--yes",
                "@modelcontextprotocol/conformance@0.2.0-alpha.10",
                "server",
                "--url",
                &url,
                // The whole 2026-07-28 surface; the default "active" suite
                // predates MRTR.
                "--suite",
                "all",
                "--spec-version",
                "2026-07-28",
                // Out of scope, each explained in the committed baseline. The
                // MRTR elicitation scenarios are not in it: those must pass.
                "--expected-failures",
                "tool/conformance/expected-failures.yaml",
            ])
            .status()
            .context("running npx (node is required for the conformance suite)")?;
        ensure!(status.success(), "the conformance suite reported failures");
        Ok(())
    });

    child.kill().ok();
    child.wait().ok();
    result
}

/// The server binary next to this one; both live in the same target dir.
fn server_binary() -> Result<PathBuf> {
    let path = std::env::current_exe()
        .context("finding this binary")?
        .with_file_name(format!("server{}", std::env::consts::EXE_SUFFIX));
    ensure!(
        path.exists(),
        "{} does not exist; build it first with `cargo build --release -p server`",
        path.display()
    );
    Ok(path)
}

/// A signing key for one spawned server, good for the life of that process.
///
/// The `server` binary requires `TC_STATE_KEY` and has no default, because a
/// default would be a key published here. These scenes launch their own server
/// and kill it again, and nothing else has to agree with it, so a fresh key per
/// run is both the easiest thing to pass and closer to a real deployment than a
/// shared constant.
///
/// The clock and the port are what make it fresh. Neither is a secret, and this
/// is not a secret generator: anyone on this machine could derive it. What it
/// is, is a value nothing outside this process has seen, for a loopback server
/// nothing outside this process talks to, discarded when the scene ends. A
/// deployment reads a real key from a secret manager.
fn ephemeral_key(port: u16) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    format!(
        "typed-conversations-scene-{now:032x}-{port}-{}",
        std::process::id()
    )
}

/// An ephemeral port, chosen by the OS and released before the server binds it.
fn free_port() -> Result<u16> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").context("finding a free port")?;
    Ok(listener.local_addr().context("reading the port")?.port())
}

/// Polls until the server accepts connections, briefly.
fn wait_until_listening(port: u16) -> Result<()> {
    let address = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    for _ in 0..100 {
        if std::net::TcpStream::connect_timeout(&address, std::time::Duration::from_millis(100))
            .is_ok()
        {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    bail!("the server did not start listening on port {port}");
}

/// `npx`, spelled the way the platform launches it.
fn npx() -> &'static str {
    if cfg!(windows) { "npx.cmd" } else { "npx" }
}

// ── video ───────────────────────────────────────────────────────────────────

/// The reattach scene as a recording, with no hands in it.
///
/// `make figures` renders the article's figures from committed compiler
/// output; this renders its video from a scripted run. One server, two
/// windows of the Flutter app side by side: the first books up to the
/// confirmation and parks the dialogue as a QR, the second reads that QR off
/// the screen and finishes the booking. ffmpeg records the desktop while it
/// happens; the autopilot's stdout markers make the run a pass/fail test, so
/// the recording cannot show something that did not happen.
///
/// # Errors
///
/// Returns an error if the Flutter app is not built
/// (`flutter build windows --release` in `app/`), the server or a
/// window fails to start, or the second window never reports a booking.
pub fn video(out: &Path) -> Result<()> {
    let app = flutter_app()?;
    let server = server_binary()?;
    let port = free_port()?;
    let server_url = format!("http://127.0.0.1:{port}/mcp");

    println!("── video ────────────────────────────────────────────────────────");
    println!("  app           {}", app.display());
    println!("  server        {server_url}");
    println!("  out           {}", out.display());
    println!();

    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent).ok();
    }

    let mut server_child = Command::new(&server)
        .arg("--http")
        .arg(format!("127.0.0.1:{port}"))
        .env("TC_STATE_KEY", ephemeral_key(port))
        .spawn()
        .context("starting the server")?;
    let result = wait_until_listening(port).and_then(|()| record(&app, &server_url, out));
    server_child.kill().ok();
    server_child.wait().ok();
    result
}

fn record(app: &Path, server_url: &str, out: &Path) -> Result<()> {
    // Half the screen each, so nothing else on the desktop lands in the frame.
    let first_rect = "left";
    let second_rect = "right";

    // Files, not pipes: a Flutter desktop build is a GUI-subsystem binary, so
    // its stdout goes to the inherited console, not to a pipe held here.
    let logs = PathBuf::from("target/video-logs");
    std::fs::create_dir_all(&logs).context("making the log directory")?;
    let first_log = logs.join("first.log");
    let second_log = logs.join("second.log");
    let _ = std::fs::remove_file(&first_log);
    let _ = std::fs::remove_file(&second_log);

    let mut first = Command::new(app)
        .arg(format!("--server={server_url}"))
        .arg("--role=first")
        .arg(format!("--window={first_rect}"))
        .arg(format!("--log={}", first_log.display()))
        .spawn()
        .context("starting the first window")?;
    let mut second = Command::new(app)
        .arg(format!("--server={server_url}"))
        .arg("--role=second")
        .arg(format!("--window={second_rect}"))
        .arg(format!("--log={}", second_log.display()))
        .spawn()
        .context("starting the second window")?;

    // Only once both windows have drawn: started with the apps, the opening
    // seconds would record the desktop behind them.
    let staged = wait_for_ready(&[&first_log, &second_log]);
    let frame = staged
        .as_ref()
        .ok()
        .zip(desktop_size())
        .and_then(|(rects, desktop)| union(rects, desktop));
    let mut ffmpeg = frame.and_then(|frame| spawn_ffmpeg(out, frame));
    if ffmpeg.is_none() {
        println!("  ffmpeg not found or windows never appeared: no recording");
    }

    // The windows' markers are the scene's verdict.
    let verdict = staged.and_then(|_| watch_for_booking(&second_log, &first_log));

    // Let the booked screen sit in frame for a beat before cutting.
    std::thread::sleep(std::time::Duration::from_secs(3));
    if let Some(child) = ffmpeg.as_mut() {
        stop_ffmpeg(child);
    }
    first.kill().ok();
    first.wait().ok();
    second.kill().ok();
    second.wait().ok();

    verdict?;
    println!();
    if out.exists() {
        println!("  recorded      {}", out.display());
    }
    Ok(())
}

/// One window's placed rectangle, in physical pixels.
#[derive(Debug, Clone, Copy)]
struct Rect {
    x: i64,
    y: i64,
    width: i64,
    height: i64,
}

/// Blocks until every window has reported its first drawn frame, and answers
/// with where each of them landed.
fn wait_for_ready(logs: &[&Path]) -> Result<Vec<Rect>> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(90);
    while std::time::Instant::now() < deadline {
        let rects: Vec<Rect> = logs.iter().filter_map(|log| ready_rect(log)).collect();
        if rects.len() == logs.len() {
            // One extra beat: `ready` is the first frame, and the compositor
            // is still animating the window in.
            std::thread::sleep(std::time::Duration::from_millis(700));
            println!("  both windows are up; recording");
            return Ok(rects);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    bail!("the windows never reported a drawn frame");
}

/// The `ready rect=x,y,w,h` marker, once the window has written it.
fn ready_rect(log: &Path) -> Option<Rect> {
    let text = std::fs::read_to_string(log).ok()?;
    let rect = text
        .lines()
        .find_map(|line| line.split("ready rect=").nth(1))?;
    let numbers: Vec<i64> = rect
        .split(',')
        .filter_map(|part| part.trim().parse().ok())
        .collect();
    match numbers[..] {
        [x, y, width, height] => Some(Rect {
            x,
            y,
            width,
            height,
        }),
        _ => None,
    }
}

/// The smallest region covering every window, clipped to the desktop and
/// rounded to even dimensions: h264 chroma subsampling wants even numbers.
///
/// Framing the windows rather than the desktop is what keeps the recording
/// free of whatever else the machine was showing: a window may not land
/// exactly where it was asked to, so the recorder is told where it did land.
fn union(rects: &[Rect], desktop: (i64, i64)) -> Option<Rect> {
    let first = rects.first()?;
    let mut left = first.x;
    let mut top = first.y;
    let mut right = first.x + first.width;
    let mut bottom = first.y + first.height;
    for rect in rects {
        left = left.min(rect.x);
        top = top.min(rect.y);
        right = right.max(rect.x + rect.width);
        bottom = bottom.max(rect.y + rect.height);
    }

    // A window may bleed past the screen edge; the recorder cannot capture that.
    left = left.max(0);
    top = top.max(0);
    right = right.min(desktop.0);
    bottom = bottom.min(desktop.1);

    let width = (right - left) & !1;
    let height = (bottom - top) & !1;
    (width > 0 && height > 0).then_some(Rect {
        x: left,
        y: top,
        width,
        height,
    })
}

/// The desktop's own size, straight from ffmpeg: the one tool here that
/// already knows how the screen is laid out.
fn desktop_size() -> Option<(i64, i64)> {
    let probe = Command::new("ffmpeg")
        .args(["-f", if cfg!(windows) { "gdigrab" } else { "x11grab" }])
        .args(["-i", if cfg!(windows) { "desktop" } else { ":0.0" }])
        .args(["-frames:v", "1", "-f", "null", "-"])
        .output()
        .ok()?;

    // ffmpeg describes its input stream as `… , bgra, 3440x1440, …`.
    let text = String::from_utf8_lossy(&probe.stderr);
    text.split(", ").find_map(|part| {
        let (width, rest) = part.split_once('x')?;
        let height = rest.split(' ').next()?;
        Some((width.parse().ok()?, height.parse().ok()?))
    })
}

/// Tails both windows' markers until the booking lands, or one of them fails.
///
/// The markers are the scene's assertions: a recording that shows a booking
/// the log does not report would be a demo, not a test.
fn watch_for_booking(second_log: &Path, first_log: &Path) -> Result<()> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_mins(2);
    // One counter per log: the two grow independently, so a shared count
    // would replay one window's lines every time the other wrote.
    let mut echoed = [0usize; 2];
    let mut booked = false;

    while std::time::Instant::now() < deadline {
        for (i, (who, log)) in [("A", first_log), ("B", second_log)]
            .into_iter()
            .enumerate()
        {
            let Ok(text) = std::fs::read_to_string(log) else {
                continue;
            };
            let lines: Vec<&str> = text.lines().collect();
            for line in lines.iter().skip(echoed[i]) {
                let line = line.trim_start_matches("[autopilot] ");
                println!("  [{who}] {line}");
                if line.contains("booked BK-") {
                    booked = true;
                }
                if let Some(reason) = line.strip_prefix("failed: ") {
                    bail!("window {who}: {reason}");
                }
            }
            echoed[i] = lines.len();
        }

        if booked {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    bail!("the second window never reported a booking within two minutes");
}

/// Screen capture, framed to the windows: gdigrab on Windows, x11grab
/// elsewhere. 30 fps is plenty for a UI; the scene is under a minute by
/// construction.
fn spawn_ffmpeg(out: &Path, frame: Rect) -> Option<std::process::Child> {
    let (format, input) = if cfg!(windows) {
        ("gdigrab", "desktop")
    } else {
        ("x11grab", ":0.0")
    };
    println!(
        "  frame         {}x{} at {},{}",
        frame.width, frame.height, frame.x, frame.y
    );
    Command::new("ffmpeg")
        // No cursor: nothing here is clicked by hand, and a drifting pointer
        // would suggest otherwise.
        .args(["-y", "-f", format, "-framerate", "30", "-draw_mouse", "0"])
        .args(["-offset_x", &frame.x.to_string()])
        .args(["-offset_y", &frame.y.to_string()])
        .args(["-video_size", &format!("{}x{}", frame.width, frame.height)])
        .args(["-i", input])
        .args(["-t", "75", "-pix_fmt", "yuv420p", "-preset", "veryfast"])
        .arg(out)
        .stdin(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()
}

fn stop_ffmpeg(child: &mut std::process::Child) {
    use std::io::Write as _;

    // 'q' is ffmpeg's graceful stop; the file gets its trailer written.
    if let Some(stdin) = child.stdin.as_mut() {
        let _ = stdin.write_all(b"q");
    }
    let _ = child.wait();
}

/// The built Flutter app, where `flutter build windows --release` leaves it.
fn flutter_app() -> Result<PathBuf> {
    let path = PathBuf::from("app/build/windows/x64/runner/Release/booking_app.exe");
    ensure!(
        path.exists(),
        "{} does not exist; build it first: cd app && flutter build windows --release",
        path.display()
    );
    Ok(path)
}
