//! The article's figures, rendered from the committed compiler output.
//!
//! Not screenshots. The `.stderr` files under `crates/illegal-dialogues` are the
//! source of truth, and CI re-renders and diffs, so a rustc release that
//! rewords a diagnostic fails the build instead of leaving a stale picture in a
//! published post.
//!
//! The SVG is written by hand rather than by a charting crate: it is a terminal
//! in a box, and the only interesting part is that the colours match what rustc
//! actually prints.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use anyhow::{Context as _, Result};

/// Where the fixtures live, relative to the workspace root.
const DIALOGUES: &str = "crates/illegal-dialogues/dialogues";

/// A terminal's worth of monospace, in CSS pixels.
const CHAR_WIDTH: f32 = 8.4;
const LINE_HEIGHT: f32 = 20.0;
const PADDING: f32 = 20.0;

/// Renders every committed `.stderr` into `out`.
///
/// # Errors
///
/// Returns an error if the fixtures cannot be read or the output cannot be
/// written.
pub fn render(out: &Path) -> Result<()> {
    fs::create_dir_all(out).with_context(|| format!("creating {}", out.display()))?;

    let mut names: Vec<String> = fs::read_dir(DIALOGUES)
        .with_context(|| format!("reading {DIALOGUES}"))?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            (path.extension()? == "stderr")
                .then(|| path.file_stem()?.to_str().map(ToString::to_string))?
        })
        .collect();
    names.sort();

    for name in &names {
        let source = fs::read_to_string(Path::new(DIALOGUES).join(format!("{name}.stderr")))
            .with_context(|| format!("reading {name}.stderr"))?;
        let svg = to_svg(&source);
        let target = out.join(format!("{name}.svg"));
        write_if_changed(&target, &svg)?;
        println!("  {}", target.display());
    }

    prune(out, &names)?;

    println!(
        "{} figure(s) rendered from committed compiler output",
        names.len()
    );
    Ok(())
}

/// Deletes the figures in `out` that no longer have a fixture behind them.
///
/// Rendering alone does not make the CI job a gate. It re-renders and diffs, so
/// it sees a figure that changed and a figure that appeared — but a directory
/// only ever added to cannot show a *removal*. Delete an illegal dialogue and
/// its `.svg` stays committed, the diff stays empty, and the article keeps a
/// picture of a case the repository no longer makes.
fn prune(out: &Path, rendered: &[String]) -> Result<()> {
    for entry in fs::read_dir(out).with_context(|| format!("reading {}", out.display()))? {
        let path = entry
            .with_context(|| format!("reading {}", out.display()))?
            .path();
        if path.extension().is_some_and(|e| e == "svg")
            && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
            && !rendered.iter().any(|name| name == stem)
        {
            fs::remove_file(&path).with_context(|| format!("removing {}", path.display()))?;
            println!("  removed {} (no fixture behind it)", path.display());
        }
    }
    Ok(())
}

/// Writes only when the contents differ, so a no-op run leaves mtimes alone.
fn write_if_changed(path: &Path, contents: &str) -> Result<()> {
    if fs::read_to_string(path).is_ok_and(|existing| existing == contents) {
        return Ok(());
    }
    fs::write(path, contents).with_context(|| format!("writing {}", path.display()))
}

/// One diagnostic, as an SVG.
fn to_svg(diagnostic: &str) -> String {
    let lines: Vec<&str> = diagnostic.lines().collect();
    let widest = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);

    #[allow(
        clippy::cast_precision_loss,
        reason = "a diagnostic is tens of characters wide, not millions"
    )]
    let width = widest as f32 * CHAR_WIDTH + PADDING * 2.0;
    #[allow(
        clippy::cast_precision_loss,
        reason = "a diagnostic is tens of lines tall, not millions"
    )]
    let height = lines.len() as f32 * LINE_HEIGHT + PADDING * 2.0;

    let mut svg = String::with_capacity(diagnostic.len() * 4);
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width:.0}" height="{height:.0}" viewBox="0 0 {width:.0} {height:.0}" role="img" aria-label="rustc diagnostic">"#
    );
    // Two hashes, because the fill colours contain `"#` and one would end the
    // raw string in the middle of a hex code.
    let _ = writeln!(
        svg,
        r##"  <rect width="100%" height="100%" rx="8" fill="#1c1b22"/>"##
    );
    let _ = writeln!(
        svg,
        r#"  <g font-family="ui-monospace, SFMono-Regular, Menlo, Consolas, monospace" font-size="13.5">"#
    );

    for (i, line) in lines.iter().enumerate() {
        #[allow(
            clippy::cast_precision_loss,
            reason = "line numbers here are small integers"
        )]
        let y = PADDING + LINE_HEIGHT * (i as f32 + 0.8);
        let _ = writeln!(
            svg,
            r#"    <text x="{PADDING:.0}" y="{y:.1}" fill="{}" xml:space="preserve">{}</text>"#,
            colour(line),
            escape(line)
        );
    }

    svg.push_str("  </g>\n</svg>\n");
    svg
}

/// rustc's own palette, near enough: errors red, helps and notes green, the
/// gutter and the underlines blue, everything else plain.
fn colour(line: &str) -> &'static str {
    let trimmed = line.trim_start();
    if trimmed.starts_with("error") {
        "#f87171"
    } else if trimmed.starts_with("help:") || trimmed.starts_with("= help:") {
        "#4ade80"
    } else if trimmed.starts_with("note:") || trimmed.starts_with("= note:") {
        "#a5b4fc"
    } else if trimmed.starts_with("-->") || trimmed.starts_with('|') || trimmed.starts_with("::: ")
    {
        "#7dd3fc"
    } else if trimmed.contains('^') {
        "#fca5a5"
    } else {
        "#e5e7eb"
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_diagnostic_becomes_valid_svg_with_one_text_element_per_line() {
        let svg = to_svg("error[E0599]: no method named `result`\n  --> a.rs:1:1\n   |\n");
        assert!(svg.starts_with("<svg"));
        assert!(svg.ends_with("</svg>\n"));
        assert_eq!(svg.matches("<text").count(), 3);
    }

    #[test]
    fn markup_in_a_diagnostic_is_escaped_rather_than_emitted() {
        let svg = to_svg("expected `Session<Done>`, found `Session<Idle>`");
        assert!(svg.contains("Session&lt;Done&gt;"));
        assert!(!svg.contains("Session<Done>"));
    }

    #[test]
    fn the_error_line_is_the_one_that_stands_out() {
        assert_eq!(colour("error[E0382]: use of moved value"), "#f87171");
        assert_eq!(colour("  = note: the method was found for"), "#a5b4fc");
        assert_eq!(colour("  --> dialogues/a.rs:1:1"), "#7dd3fc");
    }
}
