# What each Ambience effect costs

    cargo build --release --features selftest --bin nookly-ambience
    python tools/ambience/measure.py out.json --builds before=DIR,after=DIR

`DIR` holds a `nookly-ambience.exe` built with `--features selftest`. It runs
*beside* the one in use (its own window class and mutex) on a made-up desktop
that is the same each time, so your own windows don't change the numbers.
Things fall over your real windows meanwhile; clicks pass through.

Each effect runs alone, then all together, then with a maximized window
covering the desktop (`...-covered`). Builds take turns. Written down:

- processor use of Ambience and of dwm.exe, which puts the picture on the
  screen (million cycles a second, percent of one core, wake-ups),
- graphics use of both, the processor's power, and Ambience's memory,
- from Ambience itself: cycles a frame spent moving things, listing what to
  draw, and drawing.

Anything else the PC does counts in the dwm and power columns, so compare
builds only within one run, and leave the PC alone.

Without a screen: `cargo test --release --bin nookly-ambience -- --ignored
--nocapture cost`.
