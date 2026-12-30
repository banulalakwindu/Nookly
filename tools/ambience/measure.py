"""What each Ambience effect costs, one by one. See README.md.

    python tools/ambience/measure.py out.json --builds before=DIR,after=DIR [--secs 8] [--turns 1] [--only snow,rain] [--warm 120]
"""
import argparse
import ctypes as C
import json
import os
import statistics
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'idle'))
from measure import look, gpu, rest_for, listen, NOISE  # noqa: E402

pdh = C.WinDLL('pdh')

# As Settings > Ambience sets them at "normal" (config.rs).
SETUPS = {
    # (Its window there, nothing falling: what the PC does anyway.)
    'nothing': '--snow 0',
    'snow': '--snow 400',
    'rain': '--rain 450',
    'petals': '--petals 110',
    'leaves': '--leaves 45',
    'sand': '--sand 700',
    'sand-storm': '--sand 700 --wind storm',
    'snow-heavy-60': '--snow 800 --fps 60',
    'all': '--snow 400 --rain 450 --petals 110 --leaves 45 --sand 700 --wind right',
    'snow-covered': '--snow 400 --stage covered',
    'rain-covered': '--rain 450 --stage covered',
    'all-covered': '--snow 400 --rain 450 --petals 110 --leaves 45 --sand 700 --stage covered',
}


class Item(C.Structure):
    _fields_ = [('name', C.c_wchar_p), ('status', C.c_ulong), ('value', C.c_double)]


class Counters:
    """Processor package and graphics power (watts), and how busy the
    graphics engines are for each process (percent)."""

    def __init__(self):
        self.q = C.c_void_p()
        pdh.PdhOpenQueryW(None, 0, C.byref(self.q))
        self.c = {}
        for k, path in {'power': r'\Energy Meter(*)\Power', 'gpu': r'\GPU Engine(*)\Utilization Percentage'}.items():
            c = C.c_void_p()
            pdh.PdhAddEnglishCounterW(self.q, path, 0, C.byref(c))
            self.c[k] = c
        pdh.PdhCollectQueryData(self.q)

    def read(self, pids):
        pdh.PdhCollectQueryData(self.q)
        rows = {}
        for k, c in self.c.items():
            size, n = C.c_ulong(0), C.c_ulong(0)
            pdh.PdhGetFormattedCounterArrayW(c, 0x200, C.byref(size), C.byref(n), None)
            rows[k] = []
            if size.value:
                buf = C.create_string_buffer(size.value)
                if pdh.PdhGetFormattedCounterArrayW(c, 0x200, C.byref(size), C.byref(n), buf) == 0:
                    rows[k] = [(v.name.lower(), v.value) for v in (Item * n.value).from_buffer(buf)]
        pdh.PdhCloseQuery(self.q)
        watts = {n: round(sum(v for name, v in rows['power'] if name.endswith(n)) / 1000, 2) for n in ('_pkg', '_pp1')}
        busy = {who: round(sum(v for name, v in rows['gpu'] if name.startswith(f'pid_{p}_')), 2) for who, p in pids.items()}
        return watts, busy


def dwm():
    out = subprocess.run(['tasklist', '/fi', 'imagename eq dwm.exe', '/fo', 'csv', '/nh'], capture_output=True, text=True).stdout
    return int(out.split('","')[1])


def run(folder, args, secs, warm, dwm_pid):
    cmd = [str(Path(folder) / 'nookly-ambience.exe'), '--beside', '--warm', str(warm), '--spike', str(secs + 4), *args.split()]
    if '--stage' not in args:
        cmd += ['--stage', 'desk']
    p = subprocess.Popen(cmd, env=dict(os.environ, NOOKLY_DATA_DIR=os.environ['TEMP'] + '\\nookly-ambience-measure'))
    pids = {'ambience': p.pid, 'dwm': dwm_pid}
    try:
        rest_for(3)
        a, t0, n0, c = look(pids.values()), time.time(), NOISE[0], Counters()
        rest_for(secs)
        b, t = look(pids.values()), time.time() - t0
        watts, busy = c.read(pids)
        mem = gpu([p.pid])[p.pid]
        out = {'watts': watts, 'gpu_percent': busy, 'gpu_mb': round(sum(mem), 1), 'private_mb': round(b[p.pid]['private'], 1), 'window_events_per_s': round((NOISE[0] - n0) / t, 1)}
        for who, pid in pids.items():
            sw = sum(v - a[pid]['switches'].get(tid, 0) for tid, v in b[pid]['switches'].items())
            out[who] = {'cpu_percent_of_a_core': round((b[pid]['cpu'] - a[pid]['cpu']) / t * 100, 2), 'mcycles_per_s': round((b[pid]['cycles'] - a[pid]['cycles']) / t / 1e6, 1), 'wakeups_per_s': round(sw / t, 1)}
        p.wait(20)
        out['report'] = (Path(folder) / 'ambience_spike.txt').read_text().splitlines()[2:7]
        return out
    finally:
        if p.poll() is None:
            p.kill()


def table(res):
    print(f"{'':15}{'build':8}{'Mcyc/s':>8}{'CPU %':>7}{'wakes':>7}{'dwm Mcyc':>9}{'GPU %':>7}{'dwm GPU':>8}{'watts':>7}{'priv MB':>8}{'GPU MB':>7}")
    for name, builds in res.items():
        for build, runs in builds.items():
            m = lambda f: statistics.median(f(r) for r in runs)
            print(f"{name:15}{build:8}{m(lambda r: r['ambience']['mcycles_per_s']):8.1f}{m(lambda r: r['ambience']['cpu_percent_of_a_core']):7.2f}{m(lambda r: r['ambience']['wakeups_per_s']):7.0f}"
                  f"{m(lambda r: r['dwm']['mcycles_per_s']):9.0f}{m(lambda r: r['gpu_percent']['ambience']):7.2f}{m(lambda r: r['gpu_percent']['dwm']):8.2f}{m(lambda r: r['watts']['_pkg']):7.1f}{m(lambda r: r['private_mb']):8.1f}{m(lambda r: r['gpu_mb']):7.1f}")


if __name__ == '__main__':
    a = argparse.ArgumentParser()
    a.add_argument('out')
    a.add_argument('--builds', required=True)
    a.add_argument('--secs', type=int, default=8)
    a.add_argument('--turns', type=int, default=1)
    a.add_argument('--warm', type=int, default=120)
    a.add_argument('--only', default=','.join(SETUPS))
    a = a.parse_args()
    listen()
    builds = dict(b.split('=', 1) for b in a.builds.split(','))
    res, pid = {}, dwm()
    for turn in range(a.turns):
        for name in a.only.split(','):
            # (In turns, so what else the PC does falls on all alike.)
            for build in list(builds)[::1 if turn % 2 == 0 else -1]:
                r = run(builds[build], SETUPS[name], a.secs, a.warm, pid)
                res.setdefault(name, {}).setdefault(build, []).append(r)
                Path(a.out).write_text(json.dumps(res, indent=1))
    table(res)
    for name, bs in res.items():
        for build, runs in bs.items():
            print(name, build, *runs[-1]['report'][-2:], sep=' | ')
