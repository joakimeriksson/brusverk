"""Logo open for the five-games montage (five_games.json). Run from the repo root:
  python3 tools/clips/five_games_open.py <hd|square> <sound.wav> <out.mp4> [gain_db]

3.2 s on the brand ground: the symbol pops in on the first UI sound (0.30 s), sound arcs leave its dot,
the wordmark rises on the second (0.95 s), then the line and the claim. The sound is a Brusverk render
(render_ui seq, see five_games.sh), not a file from anywhere else.
"""
import os
import subprocess
import sys

FONTS = "target/clip-fonts"
MONO = f"{FONTS}/IBMPlexMono-Medium.ttf"
DISP = f"{FONTS}/SairaCondensed-Bold.ttf"
SYMBOL = "web/assets/brusverk-symbol.png"          # 198x250
WORDMARK = "web/assets/brusverk-wordmark-white.png"  # 703x120
C = dict(ground="0x0F141B", text="0xE8ECF1", muted="0x8593A5", accent="0xFE6A37")

mode, wav, out = sys.argv[1], sys.argv[2], sys.argv[3]
gain = float(sys.argv[4]) if len(sys.argv) > 4 else 0.0
W, H = (1920, 1080) if mode == "hd" else (1080, 1080)
D = 3.2
work = os.path.join("target", "clips_work", "five_games_open_" + mode)
os.makedirs(work, exist_ok=True)

SH = 250 if mode == "hd" else 240
SW = round(SH * 198 / 250)
WMW = 640 if mode == "hd" else 600
WMH = round(WMW * 120 / 703)
LF, CF = (32, 70) if mode == "hd" else (28, 56)
g = (34, 58, 26)
col = SH + g[0] + WMH + g[1] + LF + g[2] + CF
top = (H - col) // 2
sy, wy = top, top + SH + g[0]
ly = wy + WMH + g[1]
cy = ly + LF + g[2]


def ease(t0, d):
    return f"(1-pow(1-clip((t-{t0:.3f})/{d},0,1),3))"


n = 0


def tf(s):
    global n
    n += 1
    p = os.path.join(work, f"t{n}.txt")
    open(p, "w").write(s)
    return p


ts = 0.30
pp = f"clip((t-{ts:.3f})/0.42,0,1)"
back = f"(1+2.70158*pow({pp}-1,3)+1.70158*pow({pp}-1,2))"
# Sound arcs from the symbol's dot, as in design.py's end card.
f = SH / 250
dotx, doty = W / 2 - SW / 2 + 81 * f, sy + 162 * f
R0, span = 132 * f, 300 * f
AW, AH = int(R0 + span + 20), int(2 * 0.72 * (R0 + span) + 20)
sig = 3.4 * f * 1.4
terms = []
for a in range(3):
    ta = ts + 0.32 + 0.16 * a
    R = f"({R0:.1f}+{span / 0.85:.1f}*(T-{ta:.3f}))"
    life = f"gt(T,{ta:.3f})*clip(1-({R}-{R0:.1f})/{span:.1f},0,1)"
    terms.append(f"exp(-pow((hypot(X,Y-{AH / 2})-{R})/{sig:.2f},2))*{life}")
gate = f"clip((0.72-abs(atan2(Y-{AH / 2},X)))/0.12,0,1)"
alpha = f"255*min(1,({'+'.join(terms)}))*{gate}"

e_wm = ease(0.95, 0.4)
e_l = ease(1.30, 0.4)
e_c = ease(1.60, 0.4)
graph = [
    # Ground with a faint warm glow behind the logo.
    f"color=c={C['ground']}:s={W}x{H}:r=60:d={D},format=rgb24,"
    f"geq=r='15+20*exp(-(pow(X-{W / 2},2)+pow(Y-{sy + SH / 2},2))/{2 * (0.32 * H) ** 2:.0f})'"
    f":g='20+9*exp(-(pow(X-{W / 2},2)+pow(Y-{sy + SH / 2},2))/{2 * (0.32 * H) ** 2:.0f})'"
    f":b='27+3*exp(-(pow(X-{W / 2},2)+pow(Y-{sy + SH / 2},2))/{2 * (0.32 * H) ** 2:.0f})',noise=alls=4:allf=t,format=yuv420p[bg]",
    f"[1:v]format=rgba,scale=w='max(2,{SW}*(0.4+0.6*{back}))':h=-1:eval=frame,"
    f"fade=t=in:st={ts:.3f}:d=0.14:alpha=1[sym]",
    f"[bg][sym]overlay=x='{W / 2}-w/2':y='{sy + SH / 2}-h/2':enable='gte(t,{ts:.3f})'[a1]",
    f"color=c=black@0:s={AW}x{AH}:r=60:d={D},format=rgba,geq=r=254:g=106:b=55:a='{alpha}'[arc]",
    f"[a1][arc]overlay=x={int(dotx)}:y={int(doty - AH / 2)}:enable='between(t,{ts + 0.3:.3f},{ts + 1.7:.3f})'[a2]",
    f"[2:v]format=rgba,scale={WMW}:-1,fade=t=in:st=0.95:d=0.25:alpha=1[wm]",
    f"[a2][wm]overlay=x={(W - WMW) // 2}:y='{wy}+18*(1-{e_wm})':enable='gte(t,0.95)'[a3]",
    f"[a3]drawtext=fontfile={MONO}:textfile={tf('PROCEDURAL AUDIO FOR GAMES')}:fontsize={LF}:fontcolor={C['muted']}"
    f":x=(w-text_w)/2:y='{ly}+10*(1-{e_l})':alpha='{e_l}':enable='gte(t,1.3)',"
    f"drawtext=fontfile={DISP}:textfile={tf('Five games. Every sound synthesized live.')}:fontsize={CF}"
    f":fontcolor={C['text']}:x=(w-text_w)/2:y='{cy}+14*(1-{e_c})':alpha='{e_c}':enable='gte(t,1.6)',"
    f"format=yuv420p[v]",
    f"[0:a]aresample=48000,aformat=channel_layouts=stereo,volume={gain}dB,apad,atrim=0:{D}[a]",
]
fc = os.path.join(work, "graph.txt")
open(fc, "w").write(";\n".join(graph))
subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", wav, "-loop", "1", "-framerate", "60", "-t", str(D), "-i", SYMBOL,
                "-loop", "1", "-framerate", "60", "-t", str(D), "-i", WORDMARK, "-filter_complex_script", fc,
                "-map", "[v]", "-map", "[a]", "-t", str(D), "-c:v", "libx264", "-preset", "medium", "-crf", "14",
                "-pix_fmt", "yuv420p", "-r", "60", "-c:a", "pcm_s16le", "-ar", "48000", out], check=True)
print(out)
