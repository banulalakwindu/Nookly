# What Nookly costs at rest

    cargo build --release --features selftest
    python tools/idle/measure.py out.json

It starts the notch and Nookly Taskbar *beside* the ones you use (`--beside`:
their own window classes and mutex, a throwaway data folder, no tray icon, no
keys, and Windows' taskbar is left alone), once for each setup:

- `default`: as after installing, with the taskbar on.
- `full`: every panel and most live activities and widgets.
- `glass`: `default` with Liquid Glass.
- `hidden`: `full`, but the notch is hidden as for a full-screen app and the
  taskbar has slid away.

For each: 20 seconds to settle, 5 minutes at rest, then the notch is opened
and its panels are switched for 40 seconds, and a minute after that. It takes
about half an hour. The windows get messages; the mouse and the keyboard are
never used.

Written down, for both programs:

- **wake-ups a second**: how often Windows ran one of their threads (context
  switches). At rest this is what keeps a processor from sleeping.
- **CPU**: in percent of one processor core (Task Manager divides that by the
  number of cores), and in million cycles a second.
- **private memory** (committed), **private working set** (what Task Manager
  shows) and **GPU memory** (dedicated and shared).

How busy the PC itself was is written too (its CPU use, and how many window
events a second other programs caused): two runs are only comparable when
those are alike, so leave the PC alone meanwhile. Music isn't looked at, as
what plays would change the numbers; `--only playing` is the same as `full`
with it.

`results/before.json` and `results/after.json` are the runs from before and
after Nookly learned to sleep until something is due (five minutes at rest
each, the same PC, a video playing in a browser on it).
