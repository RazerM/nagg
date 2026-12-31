"""Render the hyperfine 2 JSON files as a pair of SVG dot plots."""

import json
import math
from itertools import pairwise

from run import THREADS, TOOLS
from setup import HERE, WORK


def duration(seconds):
    return f"{seconds * 1000:.3g} ms" if seconds < 1 else f"{seconds:.3g} s"


def medians(tool, threads):
    results = json.loads((WORK / f"{tool}-{threads}.json").read_text())["results"]
    return [result["summary"]["time_wall_clock"]["median"] for result in results]


def plot(theme, text, muted, grid, accent):
    rows = {
        "nagg": [medians("nagg", threads) for threads in THREADS],
        "gdstyle": [medians("gdstyle", threads) for threads in THREADS],
        "gdck": [medians("gdck", 1)],
        "gdtoolkit": [medians("gdtoolkit", 1)],
    }
    times = [time for row in rows.values() for pair in row for time in pair]
    start = math.floor(math.log10(min(times)))
    stop = math.ceil(math.log10(max(times)))
    # Right edge of the column, color and fill for each number of threads.
    columns = [(572, muted, "none"), (664, accent, "none"), (756, accent, accent)]

    def x(seconds):
        return round(180 + 286 * (math.log10(seconds) - start) / (stop - start), 1)

    def dot(left, y, color, fill):
        return (
            f'<circle cx="{left}" cy="{y}" r="4" stroke="{color}" stroke-width="2" '
            f'fill="{fill}"/>'
        )

    svg = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 760 352" role="img">',
        "<title>Median wall time on 1,873 GDScript files. Lower is better.</title>",
        (
            f'<g font-family="system-ui, sans-serif" font-size="14" fill="{text}" '
            'style="font-variant-numeric:tabular-nums">'
        ),
    ]
    for index, title in enumerate(("Lint", "Format check")):
        top = 22 + index * 178
        svg.append(
            f'<text x="4" y="{top}" font-size="16" font-weight="700">{title}</text>'
        )
        for threads, (right, color, fill) in zip(THREADS, columns, strict=True):
            label = "1 thread" if threads == 1 else f"{threads} threads"
            svg.append(dot(right - 72, top - 5, color, fill))
            svg.append(
                f'<text x="{right}" y="{top}" text-anchor="end" fill="{color}">{label}</text>'
            )
        for power in range(start, stop + 1):
            tick = 10**power
            left = x(tick)
            svg.append(f'<path d="M{left} {top + 12}v127" stroke="{grid}"/>')
            svg.append(
                f'<text x="{left}" y="{top}" text-anchor="middle" fill="{muted}">'
                f"{duration(tick)}</text>"
            )
        for row, (tool, results) in enumerate(rows.items()):
            y = top + 28 + row * 32
            command = TOOLS[tool][index]
            weight = 700 if tool == "nagg" else 400
            svg.append(
                f'<path d="M180 {y}h286" stroke="{grid}" stroke-dasharray="2 4"/>'
            )
            svg.append(f'<g font-weight="{weight}">')
            svg.append(
                f'<text x="4" y="{y + 5}" font-family="ui-monospace, monospace">{command}</text>'
            )
            lefts = [x(result[index]) for result in results]
            for right, left in pairwise(lefts):
                if right - left > 10:
                    svg.append(
                        f'<path d="M{left + 5} {y}H{right - 5}" stroke="{accent}" stroke-width="2"/>'
                    )
            for left, (_, color, fill) in zip(lefts, columns, strict=False):
                svg.append(dot(left, y, color, fill))
            for number, (right, color, _) in enumerate(columns):
                if number < len(results):
                    label = duration(results[number][index])
                    color = text if number == 0 else color
                else:
                    label, color = "—", muted
                svg.append(
                    f'<text x="{right}" y="{y + 5}" text-anchor="end" fill="{color}">{label}</text>'
                )
            svg.append("</g>")
    svg.append("</g>\n</svg>")
    (HERE / f"{theme}.svg").write_text("\n".join(svg) + "\n")


if __name__ == "__main__":
    plot("light", "#24292f", "#59636e", "#d1d9e0", "#007267")
    plot("dark", "#e6edf3", "#a4afbc", "#3d4956", "#50dfca")
