.PHONY: demo scene-reattach figures conformance video

# One full dialogue, server and client in one process. No docker, no network
# setup, under a minute. This is the command the README leads with.
demo:
	cargo run -q --release -p client -- demo

# The claim of the article, as a pass/fail test: two processes, two server
# instances sharing only the signing key, and a dialogue finished by the
# instance that never started it (see crates/client/src/scene.rs).
scene-reattach:
	cargo run -q --release -p client -- scene reattach

# The article's figures, rendered from the committed .stderr files rather than
# captured from a terminal. CI re-renders and diffs, so a reworded rustc
# diagnostic fails the build instead of leaving a stale picture in the post.
figures:
	cargo run -q -p client -- figures --out docs/figures

# The official conformance suite, MRTR scenarios. Requires node on PATH.
#
# The 0.2.0-alpha.10 runner drives servers by URL over Streamable HTTP, so the
# scene starts this server on an ephemeral port, points the runner at /mcp,
# and forwards its verdict.
conformance:
	cargo build -q --release -p server
	cargo run -q --release -p client -- scene conformance

# The article's video, rendered the way its figures are: from a scripted run.
# Two app windows, one QR read off the screen, one booking, recorded by
# ffmpeg, verified by the autopilot's own output. Needs ffmpeg and a display.
#
# The last step is the still the article embeds, because a video does not
# survive RSS or a mail client. `-sseof -1.5` takes it from the end, where both
# windows are settled: the QR on the left, the finished booking on the right.
# The scene's timing is the autopilot's, so a changed script moves this frame
# and the alt text in the article describes what it no longer shows: look at
# the PNG after re-recording.
video:
	cd app && flutter build windows --release
	cargo build -q --release -p server
	cargo run -q --release -p client -- scene video
	ffmpeg -y -sseof -1.5 -i docs/media/reattach.mp4 -frames:v 1 -vf "scale=2000:-2" docs/media/reattach.png
