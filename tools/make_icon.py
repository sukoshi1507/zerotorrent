#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Draws the ZeroTorrent icon in the ZeroStack logo family (shared tile, slashed zero, one accent colour; see
../zerostack-logos/make_logos.py): the zero with a download arrow, peers of the swarm around it. Needs rsvg-convert.

usage: tools/make_icon.py   ->  assets/logo/zerotorrent.svg, packaging/icon.png (260 px), assets/images/zerotorrent.png (100 px)
"""
import math
import os
import subprocess

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
C = "#6fe3c9"  # ZeroTorrent's teal (crates/zerotorrent-ui/src/style.rs PRIMARY)


def body():
    s = []
    # peers on a ring, linked to the centre
    for i in range(8):
        a = math.tau * i / 8 + math.pi / 8
        x, y = 256 + math.cos(a) * 168, 256 + math.sin(a) * 168
        s.append(f'<line x1="{256 + math.cos(a) * 92:.1f}" y1="{256 + math.sin(a) * 92:.1f}" x2="{x - math.cos(a) * 22:.1f}" '
                 f'y2="{y - math.sin(a) * 22:.1f}" stroke-width="5" stroke-opacity=".5"/>')
        s.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="16" stroke-width="10"/>')
    # the slashed zero
    w, h = 96, 150
    s.append(f'<rect x="{256 - w / 2}" y="{256 - h / 2 - 14}" width="{w}" height="{h}" rx="{w * 0.42}" stroke-width="15"/>')
    s.append(f'<line x1="{256 - w * 0.2}" y1="{242 + h * 0.24}" x2="{256 + w * 0.2}" y2="{242 - h * 0.24}" stroke-width="12"/>')
    # the arrow down, under it
    s.append('<path d="M256 350v42M232 372l24 24 24-24" stroke-width="13"/>')
    return "".join(s)


svg = f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">
<title>ZeroTorrent</title>
<defs>
 <linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#1b2029"/><stop offset="1" stop-color="#0b0d11"/></linearGradient>
 <radialGradient id="halo" cx="50%" cy="48%" r="55%"><stop offset="0" stop-color="{C}" stop-opacity=".22"/><stop offset="1" stop-color="{C}" stop-opacity="0"/></radialGradient>
 <filter id="glow" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="9" result="b"/><feMerge><feMergeNode in="b"/><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge></filter>
 <clipPath id="t"><rect x="16" y="16" width="480" height="480" rx="108"/></clipPath>
</defs>
<rect x="16" y="16" width="480" height="480" rx="108" fill="url(#bg)"/>
<g clip-path="url(#t)">
 <rect width="512" height="512" fill="url(#halo)"/>
 <g stroke="#ffffff" stroke-opacity=".045" stroke-width="2">{''.join(f'<line x1="{i}" y1="0" x2="{i}" y2="512"/><line x1="0" y1="{i}" x2="512" y2="{i}"/>' for i in range(64, 512, 64))}</g>
</g>
<rect x="22" y="22" width="468" height="468" rx="102" fill="none" stroke="{C}" stroke-opacity=".38" stroke-width="3"/>
<g fill="none" stroke="{C}" stroke-width="3" stroke-opacity=".7" stroke-linecap="round">
 <path d="M52 92v-14a26 26 0 0 1 26-26h14"/><path d="M460 92v-14a26 26 0 0 0-26-26h-14"/>
</g>
<g filter="url(#glow)" fill="none" stroke="{C}" stroke-linecap="round" stroke-linejoin="round">{body()}</g>
</svg>
'''

src = os.path.join(ROOT, "assets", "logo", "zerotorrent.svg")
os.makedirs(os.path.dirname(src), exist_ok=True)
with open(src, "w") as f:
    f.write(svg)
for size, path in [(260, "packaging/icon.png"), (100, "assets/images/zerotorrent.png")]:
    out = os.path.join(ROOT, path)
    os.makedirs(os.path.dirname(out), exist_ok=True)
    subprocess.run(["rsvg-convert", "-w", str(size), "-h", str(size), src, "-o", out], check=True)
print("icon written")
