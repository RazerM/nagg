"""Render the hyperfine 2 JSON files as a pair of SVG dot plots."""

import json
import math

from run import TOOLS
from setup import HERE, WORK


def duration(seconds):
    return f"{seconds * 1000:.3g} ms" if seconds < 1 else f"{seconds:.3g} s"


def medians(tool, threads):
    results = json.loads((WORK / f"{tool}-{threads}.json").read_text())["results"]
    return [result["summary"]["time_wall_clock"]["median"] for result in results]


def plot(theme, text, muted, grid, accent):
    rows = {
        "nagg": (medians("nagg", 1), medians("nagg", 4)),
        "gdstyle": (medians("gdstyle", 1), medians("gdstyle", 4)),
        "gdck": (medians("gdck", 1), None),
        "gdtoolkit": (medians("gdtoolkit", 1), None),
    }
    times = [time for row in rows.values() for pair in row if pair for time in pair]
    start = math.floor(math.log10(min(times)))
    stop = math.ceil(math.log10(max(times)))

    def x(seconds):
        return round(180 + 286 * (math.log10(seconds) - start) / (stop - start), 1)

    svg = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 688 352" role="img">',
        "<title>Median wall time on 1,873 GDScript files. Lower is better.</title>",
        (
            f'<g font-family="system-ui, sans-serif" font-size="14" fill="{text}" '
            'style="font-variant-numeric:tabular-nums">'
        ),
    ]
    for index, title in enumerate(("Lint", "Format check")):
        top = 22 + index * 178
        svg.extend(
            [
                f'<text x="4" y="{top}" font-size="16" font-weight="700">{title}</text>',
                f'<circle cx="512" cy="{top - 5}" r="4" stroke="{muted}" stroke-width="2" fill="none"/>',
                f'<text x="584" y="{top}" text-anchor="end" fill="{muted}">1 thread</text>',
                f'<circle cx="607" cy="{top - 5}" r="5" fill="{accent}"/>',
                f'<text x="684" y="{top}" text-anchor="end" fill="{accent}">4 threads</text>',
            ]
        )
        for power in range(start, stop + 1):
            tick = 10**power
            left = x(tick)
            svg.append(f'<path d="M{left} {top + 12}v127" stroke="{grid}"/>')
            svg.append(
                f'<text x="{left}" y="{top}" text-anchor="middle" fill="{muted}">'
                f"{duration(tick)}</text>"
            )
        for row, (tool, (single, parallel)) in enumerate(rows.items()):
            y = top + 28 + row * 32
            command = TOOLS[tool][index]
            weight = 700 if tool == "nagg" else 400
            svg.extend(
                [
                    f'<path d="M180 {y}h286" stroke="{grid}" stroke-dasharray="2 4"/>',
                    f'<g font-weight="{weight}">',
                    f'<text x="4" y="{y + 5}" font-family="ui-monospace, monospace">{command}</text>',
                    f'<circle cx="{x(single[index])}" cy="{y}" r="4" stroke="{muted}" stroke-width="2" fill="none"/>',
                    f'<text x="584" y="{y + 5}" text-anchor="end">{duration(single[index])}</text>',
                ]
            )
            if parallel:
                left = x(parallel[index])
                right = x(single[index])
                if right - left > 10:
                    svg.append(
                        f'<path d="M{left} {y}H{right - 5}" stroke="{accent}" stroke-width="2"/>'
                    )
                svg.extend(
                    [
                        f'<circle cx="{left}" cy="{y}" r="5" fill="{accent}"/>',
                        (
                            f'<text x="684" y="{y + 5}" text-anchor="end" fill="{accent}">'
                            f"{duration(parallel[index])}</text>"
                        ),
                    ]
                )
            else:
                svg.append(
                    f'<text x="684" y="{y + 5}" text-anchor="end" fill="{muted}">—</text>'
                )
            svg.append("</g>")
    svg.append("</g>\n</svg>")
    (HERE / f"{theme}.svg").write_text("\n".join(svg) + "\n")


if __name__ == "__main__":
    plot("light", "#24292f", "#59636e", "#d1d9e0", "#007267")
    plot("dark", "#e6edf3", "#a4afbc", "#3d4956", "#50dfca")
