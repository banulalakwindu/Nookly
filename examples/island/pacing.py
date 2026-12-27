"""How evenly the island moved, from what `island --watch` saw on the screen.

Per file: new pictures a second while it moved, the time between them (usual,
95th and 99th in 100, longest), and how many took over 25 ms."""

import csv
import sys


def look(path):
    rows = [(float(r["ms"]), float(r["x"])) for r in csv.DictReader(open(path))]
    new = [rows[0]]
    for t, x in rows[1:]:
        if abs(x - new[-1][1]) > 0.02:
            new.append((t, x))
    gaps, runs, run = [], [], []
    for a, b in zip(new, new[1:]):
        # (Longer than this and it was at rest in between.)
        if b[0] - a[0] > 120:
            runs.append(run)
            run = []
        else:
            run = run or [a]
            run.append(b)
    runs.append(run)
    # Only while it really moves: 15 pixels in 100 ms or more.
    for run in runs:
        for i in range(2, len(run) - 2):
            p = run[i - 2 : i + 3]
            if abs(p[4][1] - p[0][1]) / (p[4][0] - p[0][0]) < 0.15:
                continue
            gaps.append(p[2][0] - p[1][0])
    gaps.sort()
    n = len(gaps)
    at = lambda v, q: v[min(len(v) - 1, int(len(v) * q))]
    mid = at(gaps, 0.5)
    late = sum(g > 25 for g in gaps)
    print(
        f"{path.split('/')[-1]:<22} {n:>4} frames  {1000 * n / sum(gaps):6.1f} fps  gap ms: usual {mid:.2f}, p95 {at(gaps, .95):.2f}, "
        f"p99 {at(gaps, .99):.2f}, longest {gaps[-1]:.1f}  over 25 ms: {100 * late / n:.1f}%"
    )


for f in sys.argv[1:]:
    look(f)
