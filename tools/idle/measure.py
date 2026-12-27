"""What the notch and the taskbar cost, at rest and in use. See README.md.

    python tools/idle/measure.py out.json [--rest 300] [--only default,full] [--dir target/release]
"""
import argparse
import ctypes as C
import ctypes.wintypes as W
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
nt, u32, k32, pdh = C.WinDLL('ntdll'), C.WinDLL('user32'), C.WinDLL('kernel32'), C.WinDLL('pdh')
u32.FindWindowW.restype = W.HWND
u32.PostMessageW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM]
WM_BESIDE, WM_CLOSE = 0x8000 + 77, 0x10

BASE = {
    'onboarded': 1, 'update_check': 0, 'taskbar_on': 1, 'pos': '0.2000', 'tour_version': 999,
    # Never record what the person at the PC copies.
    'clip_on': 0,
    'bar_layout': 'start:l,search:l,apps:m,@weather:m:m,@media:l:m,@system:m:m,lang:r,quick:r,@datetime:m:r,notifs:r,tray:r',
}
# (Weather asks for a big city's, not yours.)
PLACE = {'place_mode': 'manual', 'place_lat': '51.5074', 'place_lon': '-0.1278', 'place_name': 'London'}
MINIMAL = ['Now Playing', 'Timer', 'TodoList', 'Calendar', 'Widgets']
PANELS = MINIMAL + ['Notes', 'Countdowns', 'Weather', 'Shelf', 'Clipboard', 'Launcher', 'Tools', 'Mirror', 'Toggles', 'Commands', 'Volume', 'Pomodoro',
                    'Water Reminder', 'Prayer Times', 'Health', 'AI Agents', 'System Monitor']
LITE = {'hidden_panels': ','.join(p for p in PANELS if p not in MINIMAL)}
FULL = {**PLACE, 'hidden_panels': '', 'feat_downloads': 1, 'feat_meetings': 1, 'notif_on': 1, 'privacy_dots': 1, 'seconds': 0,
        'notch_layout': 'cpu|battery;wifi|volume;*pomodoro;*timer;*prayer;*music;*agents;*due', 'notch_picked': 'cpu,battery,wifi,volume,pomodoro,timer,prayer,music,agents,due', 'notch_custom': 1}
SETUPS = {
    'default': {**LITE, **PLACE},
    'full': FULL,
    'glass': {**LITE, **PLACE, 'theme': 'glass'},
    'hidden': {**FULL, 'bar_autohide': 1},
    # (Only with --only: like full, with whatever is playing.)
    'playing': FULL,
}


class Thread(C.Structure):
    _fields_ = [('kernel', C.c_int64), ('user', C.c_int64), ('create', C.c_int64), ('wait', C.c_uint32), ('start', C.c_void_p), ('pid', C.c_void_p),
                ('tid', C.c_void_p), ('prio', C.c_int32), ('base', C.c_int32), ('switches', C.c_uint32), ('state', C.c_uint32), ('reason', C.c_uint32)]


class Process(C.Structure):
    _fields_ = [('next', C.c_uint32), ('threads', C.c_uint32), ('private_ws', C.c_int64), ('faults', C.c_uint32), ('peak_threads', C.c_uint32),
                ('cycles', C.c_uint64), ('create', C.c_int64), ('user', C.c_int64), ('kernel', C.c_int64), ('name_len', C.c_uint16), ('name_max', C.c_uint16),
                ('name', C.c_void_p), ('prio', C.c_int32), ('pid', C.c_void_p), ('parent', C.c_void_p), ('handles', C.c_uint32), ('session', C.c_uint32),
                ('key', C.c_void_p), ('peak_virtual', C.c_size_t), ('virtual', C.c_size_t), ('page_faults', C.c_uint32), ('peak_ws', C.c_size_t),
                ('ws', C.c_size_t), ('q1', C.c_size_t), ('q2', C.c_size_t), ('q3', C.c_size_t), ('q4', C.c_size_t), ('pagefile', C.c_size_t),
                ('peak_pagefile', C.c_size_t), ('private', C.c_size_t), ('io', C.c_int64 * 6)]


def look(pids):
    """Per process: context switches of each thread (each is one wake-up or a
    little more), CPU seconds, cycles, private memory and private working set."""
    n = C.c_ulong(1 << 20)
    while True:
        buf = C.create_string_buffer(n.value)
        st = nt.NtQuerySystemInformation(5, buf, n, C.byref(n)) & 0xFFFFFFFF
        if st == 0:
            break
        n = C.c_ulong(n.value + (1 << 18))
    out, at = {}, 0
    while True:
        p = Process.from_buffer(buf, at)
        if (p.pid or 0) in pids:
            th = [Thread.from_buffer(buf, at + C.sizeof(Process) + i * C.sizeof(Thread)) for i in range(p.threads)]
            out[p.pid] = {'switches': {t.tid: t.switches for t in th}, 'cpu': (p.user + p.kernel) / 1e7, 'cycles': p.cycles,
                          'private': p.private / 2**20, 'private_ws': p.private_ws / 2**20, 'threads': p.threads, 'handles': p.handles}
        if not p.next:
            return out
        at += p.next


class Value(C.Structure):
    _fields_ = [('name', W.LPWSTR), ('status', W.DWORD), ('value', C.c_int64)]


def gpu(pids):
    """Dedicated and shared GPU memory of each process, MB."""
    q = C.c_void_p()
    pdh.PdhOpenQueryW(None, 0, C.byref(q))
    out = {p: [0.0, 0.0] for p in pids}
    cs = []
    for k in ('Dedicated Usage', 'Shared Usage'):
        c = C.c_void_p()
        pdh.PdhAddEnglishCounterW(q, rf'\GPU Process Memory(*)\{k}', 0, C.byref(c))
        cs.append(c)
    pdh.PdhCollectQueryData(q)
    for i, c in enumerate(cs):
        size, n = W.DWORD(0), W.DWORD(0)
        pdh.PdhGetFormattedCounterArrayW(c, 0x400, C.byref(size), C.byref(n), None)
        if not size.value:
            continue
        buf = C.create_string_buffer(size.value)
        pdh.PdhGetFormattedCounterArrayW(c, 0x400, C.byref(size), C.byref(n), buf)
        for v in (Value * n.value).from_buffer(buf):
            for p in pids:
                if v.name.startswith(f'pid_{p}_'):
                    out[p][i] += v.value / 2**20
    pdh.PdhCloseQuery(q)
    return out


def idle_secs():
    class L(C.Structure):
        _fields_ = [('cb', W.UINT), ('t', W.DWORD)]
    l = L(8, 0)
    u32.GetLastInputInfo(C.byref(l))
    return ((k32.GetTickCount() - l.t) & 0xFFFFFFFF) / 1000


HOOK = C.WINFUNCTYPE(None, W.HANDLE, W.DWORD, W.HWND, W.LONG, W.LONG, W.DWORD, W.DWORD)
NOISE = [0]
HOOKED = HOOK(lambda *_: NOISE.__setitem__(0, NOISE[0] + 1))


def listen():
    """Count what the PC itself is doing: windows coming, going and changing
    their names (and the mouse pointer its shape). It tells how fair a
    comparison of two runs is."""
    u32.SetWinEventHook.restype = W.HANDLE
    for lo, hi in ((0x8000, 0x8003), (0x800C, 0x800C)):
        u32.SetWinEventHook(lo, hi, None, HOOKED, 0, 0, 2)


def rest_for(secs):
    end, m = time.time() + secs, W.MSG()
    while (left := end - time.time()) > 0:
        u32.MsgWaitForMultipleObjectsEx(0, None, int(left * 1000) + 1, 0x4FF, 4)
        while u32.PeekMessageW(C.byref(m), None, 0, 0, 1):
            u32.DispatchMessageW(C.byref(m))


def span(pids, secs, step=None):
    """Watch for `secs`; `step(i)` runs every 0.75 s meanwhile."""
    a, t0, noise = look(pids.values()), time.time(), NOISE[0]
    used, i, looks = 0, 0, []
    while time.time() - t0 < secs:
        if step:
            step(i)
            i += 1
            rest_for(0.75)
        else:
            rest_for(min(5, max(0.1, secs - (time.time() - t0))))
        used += idle_secs() < 5
        looks.append(look(pids.values()))
    b, t = looks[-1], time.time() - t0
    g = gpu(pids.values())
    out = {}
    for name, p in pids.items():
        if p not in b:
            out[name] = 'ended'
            continue
        d = {tid: v - a[p]['switches'].get(tid, 0) for tid, v in b[p]['switches'].items()}
        out[name] = {
            'wakeups_per_s': round(sum(d.values()) / t, 2),
            'busiest_threads_per_s': [round(v / t, 2) for v in sorted(d.values(), reverse=True)[:6] if v / t >= 0.01],
            'cpu_ms': round((b[p]['cpu'] - a[p]['cpu']) * 1000, 1),
            'cpu_percent_of_a_core': round((b[p]['cpu'] - a[p]['cpu']) / t * 100, 3),
            'mcycles_per_s': round((b[p]['cycles'] - a[p]['cycles']) / t / 1e6, 3),
            'private_mb': round(b[p]['private'], 1),
            'private_mb_most': round(max(x[p]['private'] for x in looks if p in x), 1),
            'private_ws_mb': round(b[p]['private_ws'], 1),
            'gpu_dedicated_mb': round(g[p][0], 1), 'gpu_shared_mb': round(g[p][1], 1),
            'threads': b[p]['threads'], 'handles': b[p]['handles'],
        }
    out['seconds'] = round(t, 1)
    out['window_events_per_s'] = round((NOISE[0] - noise) / t, 1)
    out['pc_in_use'] = round(used / max(1, len(looks)), 2)
    return out


def window(cls):
    return u32.FindWindowW(cls, None)


def run(name, folder, rest):
    data = Path(tempfile.mkdtemp(prefix='nookly-idle-'))
    ps = {}
    try:
        (data / 'settings.txt').write_text(''.join(f'{k}={v}\n' for k, v in {**BASE, **SETUPS[name]}.items()), encoding='utf-8')
        env = dict(os.environ, NOOKLY_DATA_DIR=str(data))
        ps['notch'] = subprocess.Popen([str(folder / 'nookly.exe'), '--beside', *([] if name == 'playing' else ['--quiet'])], env=env)
        time.sleep(3)
        ps['taskbar'] = subprocess.Popen([str(folder / 'nookly-taskbar.exe'), '--beside'], env=env)
        time.sleep(4)
        notch = window('NooklyNotchBeside')
        if not notch or not window('NooklyTaskbarBeside'):
            sys.exit('It did not start (nookly.exe needs --features selftest).')
        send = lambda n: u32.PostMessageW(notch, WM_BESIDE, n, 0)
        if name == 'hidden':
            send(3)
        pids = {k: p.pid for k, p in ps.items()}
        time.sleep(20)
        out = {'rest': span(pids, rest)}
        if name != 'hidden':
            # Open, twelve panels, close; again and again for 40 s.
            out['use'] = span(pids, 40, lambda i: send([1, *[2] * 12, 0, 9][i % 15] if i % 15 < 14 else 0))
            send(0)
            time.sleep(10)
            out['after_use'] = span(pids, min(rest, 60))
        return out
    finally:
        for f in data.glob('*crash*'):
            print(name, f.name, f.read_text(errors='replace'), flush=True)
        print(name, {k: p.poll() for k, p in ps.items() if p.poll() is not None} or '', flush=True)
        for cls in ('NooklyTaskbarBeside', 'NooklyNotchBeside'):
            if h := window(cls):
                u32.PostMessageW(h, WM_CLOSE, 0, 0)
        for p in ps.values():
            try:
                p.wait(4)
            except subprocess.TimeoutExpired:
                p.kill()
                p.wait()
        shutil.rmtree(data, ignore_errors=True)


def table(res):
    print(f"{'':10}{'':11}{'':9}{'wakes/s':>8}{'CPU %':>8}{'Mcyc/s':>8}{'private':>9}{'priv. WS':>9}{'GPU':>7}")
    for name, r in res.items():
        for when, s in r.items():
            print(f"{name:10}{when:11}{s['seconds']:.0f} s, the PC: {s['window_events_per_s']} window events/s, in use {s['pc_in_use']:.0%} of the time")
            for who in ('notch', 'taskbar'):
                v = s[who]
                if isinstance(v, str):
                    print(f'{name:10}{when:11}{who:9}{v}')
                    continue
                print(f"{name:10}{when:11}{who:9}{v['wakeups_per_s']:8.2f}{v['cpu_percent_of_a_core']:8.3f}{v['mcycles_per_s']:8.2f}{v['private_mb']:9.1f}{v['private_ws_mb']:9.1f}{v['gpu_dedicated_mb'] + v['gpu_shared_mb']:7.1f}  {v['busiest_threads_per_s']}")


if __name__ == '__main__':
    a = argparse.ArgumentParser()
    a.add_argument('out')
    a.add_argument('--rest', type=float, default=300)
    a.add_argument('--only', default='default,full,glass,hidden')
    a.add_argument('--dir', default=str(ROOT / 'target' / 'release'))
    a = a.parse_args()
    listen()
    if Path(a.out).exists():
        res = json.loads(Path(a.out).read_text())
    else:
        res = {}
    for name in a.only.split(','):
        res[name] = run(name, Path(a.dir), a.rest)
        Path(a.out).write_text(json.dumps(res, indent=1))
        print(name, 'done', flush=True)
    table(res)
