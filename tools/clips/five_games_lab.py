# /// script
# dependencies = ["playwright"]
# ///
"""Sound Lab finale for the five-games montage: the Lab (web/lab.html) driven by a scripted input timeline,
filmed in headless Chrome, with the identical timeline rendered offline by Brusverk for the sound.
  uv run tools/clips/five_games_lab.py audio <render_timeline> <out.wav>
  uv run tools/clips/five_games_lab.py film <url> <hd|square> <audio.wav> <out.mov>

The film step serves nothing itself: <url> is the Lab served over http (a copy of web/ with a fresh wasm, see
five_games.sh). Nothing is injected into the page source: the script moves the Lab's own sliders and preset
menus and clicks its library and Fire buttons from outside, like a user, on the timeline below, one film frame at a
time. Chrome's own audio is not recorded; the sound is the offline render of the same generators, presets and
input keyframes (the Lab and render_timeline run the same Rust engine).
"""
import asyncio
import base64
import json
import os
import shutil
import subprocess
import sys
import tempfile

# Shots: generator, preset, start (s), length (s), params set once, inputs at the start, moves
# [t_rel, input, value, glide_s] (linear glides, as render_timeline does), fires (t_rel of a Fire press).
SHOTS = [
    dict(gen="piston", preset="Muscle V8", t=0.0, dur=6.4, mix_db=3.0,
         # external rpm: the rpm slider sets the revs (as a game with gears does); output gain 0.4 so the full pull
         # stays under full scale. lab: the same params as the Lab's tuning sliders show them (0..1).
         params={"engine/external_rpm": 1.0, "master/gain": 0.4}, lab={"engine/external_rpm": 1.0, "master/gain": 0.2},
         start={"throttle": 0.0, "load": 0.3, "rpm": 0.05},
         moves=[[0.5, "throttle", 0.75, 0.08], [0.5, "rpm", 0.45, 0.3], [0.95, "throttle", 0.0, 0.06], [0.95, "rpm", 0.05, 0.6],
                [1.7, "throttle", 0.85, 0.08], [1.7, "rpm", 0.55, 0.3], [2.15, "throttle", 0.0, 0.06], [2.15, "rpm", 0.05, 0.6],
                [2.9, "throttle", 1.0, 0.15], [2.9, "load", 0.9, 0.3], [2.9, "rpm", 0.97, 2.3],
                [5.3, "throttle", 0.0, 0.08], [5.3, "rpm", 0.1, 0.9], [5.3, "load", 0.3, 0.4]]),
    dict(gen="jungle", preset="Amazon", t=6.4, dur=3.8, mix_db=0.5, preroll=2.0, start={"time_of_day": 0.25, "density": 0.7},
         moves=[[0.3, "density", 1.0, 2.5]]),
    dict(gen="parrot", preset="Canopy macaw", t=10.2, dur=2.0, start={"excitement": 0.6}, fires=[0.15, 1.0]),
    dict(gen="frogs", preset="Coqui", t=12.2, dur=6.8, mix_db=-4.5, preroll=2.0, start={"activity": 0.8, "temperature": 0.5},
         moves=[[0.2, "activity", 1.0, 1.2], [0.6, "temperature", 0.8, 1.5]]),  # runs on under the end card (15-19 s)
]
TOTAL = 19.0  # 15 s of Lab, then the end card over it
XF = 0.12  # sound crossfade at a generator switch
# "mix_db" on a shot: its level in the film's mix (what the Lab's Vol slider would do), set from measured LUFS.


def audio(rt, out):
    tmp = tempfile.mkdtemp()
    parts = []
    for i, s in enumerate(SHOTS):
        if s.get("fires"):
            for k, f in enumerate(s["fires"]):
                p = os.path.join(tmp, f"s{i}_{k}.wav")
                mv = [f"0:preset={s['preset']}"] + [f"0:{n}={v}" for n, v in s["start"].items()]
                subprocess.run([rt, s["gen"], p, "3.0", *mv], check=True, stdout=subprocess.DEVNULL)
                parts.append((p, s["t"] + f, None, s["t"] + s["dur"] + XF, s.get("mix_db", 0.0), 0.0))
            continue
        p = os.path.join(tmp, f"s{i}.wav")
        mv = [f"0:preset={s['preset']}"] + [f"0:{n}={v}" for n, v in s.get("params", {}).items()]
        mv += [f"0:{n}={v}" for n, v in s["start"].items()]
        pr = s.get("preroll", 0.0)  # run the model this long before the shot, so a chorus is already going
        mv += [f"{max(t + pr, 0.001):.3f}:{n}={v}/{g}" for t, n, v, g in s.get("moves", [])]
        last = i == len(SHOTS) - 1
        length = s["dur"] + XF + (1.0 if last else 0.0)
        subprocess.run([rt, s["gen"], p, f"{length + pr:.3f}", *mv], check=True, stdout=subprocess.DEVNULL)
        parts.append((p, s["t"], i > 0, s["t"] + length if last else s["t"] + s["dur"] + XF, s.get("mix_db", 0.0), pr))
    ins, fc = [], []
    GAINS = [p[4] for p in parts]
    for k, (p, t0, fade_in, t_end, _g, pr) in enumerate(parts):
        ins += ["-i", p]
        d = t_end - t0
        f = f"[{k}:a]aformat=channel_layouts=stereo,volume={GAINS[k]}dB,atrim={pr:.4f}:{pr + d:.4f},asetpts=PTS-STARTPTS"
        if fade_in:
            f += f",afade=t=in:d={XF}"
        f += f",afade=t=out:st={d - XF:.4f}:d={XF},adelay={round(t0 * 1000)}|{round(t0 * 1000)}[p{k}]"
        fc.append(f)
    fc.append("".join(f"[p{k}]" for k in range(len(parts))) +
              f"amix=inputs={len(parts)}:normalize=0:duration=longest,apad,atrim=0:{TOTAL + 1.0}[a]")
    subprocess.run(["ffmpeg", "-v", "error", "-y", *ins, "-filter_complex", ";".join(fc), "-map", "[a]",
                    "-ar", "48000", "-c:a", "pcm_s16le", out], check=True)
    shutil.rmtree(tmp)
    print(out)


# The driver runs inside the page against the Lab's own controls. It is stepped from outside, one film frame at a
# time (stop motion): window.__step(t) puts every control where the timeline has it at t (switching generator,
# preset and pressing Fire when t crosses those points), waits for the page to draw, and the frame is grabbed.
# The Lab's audio keeps running in real time with the inputs held, so its spectrum shows the sound at those inputs.
DRIVER = r"""
(shots) => {
  const q = s => document.querySelector(s);
  const setInput = (name, v) => { const el = q(`#gen-inputs input[aria-label="${name}"]`); if (!el) return; el.value = v; el.dispatchEvent(new Event('input', {bubbles: true})); };
  const setParam = (name, v) => { const lab = [...document.querySelectorAll('#gen-groups label')].find(l => l.title === name); if (!lab) return; const el = lab.nextElementSibling; el.value = v; el.dispatchEvent(new Event(el.tagName === 'SELECT' ? 'change' : 'input', {bubbles: true})); };
  const open = s => {
    const b = q(`.lib-item[data-key="native:${s.gen}"]`); b.scrollIntoView({block: 'nearest'}); b.click();
    const sel = q('#gen-preset'); const i = [...sel.options].findIndex(o => o.textContent === s.preset);
    if (i > 0) { sel.value = i; sel.dispatchEvent(new Event('change', {bubbles: true})); }
    for (const k in (s.lab || {})) setParam(k, s.lab[k]);
    for (const k in s.start) setInput(k, s.start[k]);
    window.scrollTo(0, q('#gen-title').getBoundingClientRect().top + window.scrollY - 92);  // the generator panel fills the frame, below the sticky site header
  };
  let cur = -1; const fired = new Set(), vals = {};
  const frame = () => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
  window.__step = async (t) => {
    let switched = false;
    while (cur + 1 < shots.length && t >= shots[cur + 1].t) { cur++; open(shots[cur]); switched = true; }
    const s = shots[cur], rel = t - s.t;
    if (s.fires) s.fires.forEach((f, k) => { if (rel >= f && !fired.has(cur + ':' + k)) { fired.add(cur + ':' + k); q('#gen-trigger').click(); } });
    const now = {...s.start};
    for (const [mt, n, v, g] of (s.moves || [])) {
      if (rel < mt) continue;
      const from = now[n] ?? 0, k = g > 0 ? Math.min((rel - mt) / g, 1) : 1;
      now[n] = from + (v - from) * k;
    }
    for (const n in now) if (vals[cur + n] !== now[n]) { vals[cur + n] = now[n]; setInput(n, now[n]); }
    if (switched) await new Promise(r => setTimeout(r, 600));  // let the new model start sounding
    await frame();
  };
}
"""


async def film(url, mode, wav, out):
    from playwright.async_api import async_playwright
    W, H = (1920, 1080) if mode == "hd" else (1080, 1080)
    # CSS viewport and zoom: the Lab laid out at 1440x810 (or 900x900) and drawn at 1920x1080 (1080x1080).
    VW, VH, DSF = (1440, 810, 4 / 3) if mode == "hd" else (900, 900, 1.2)
    tmp = tempfile.mkdtemp()
    n = round((TOTAL + 0.5) * 60)
    async with async_playwright() as p:
        b = await p.chromium.launch(channel="chrome", headless=True, args=["--autoplay-policy=no-user-gesture-required"])
        pg = await b.new_page(viewport={"width": VW, "height": VH}, device_scale_factor=DSF)
        await pg.goto(url)
        await pg.wait_for_function("document.getElementById('audio').textContent.includes('Start')", timeout=30000)
        await pg.click("#audio")
        await pg.wait_for_timeout(1200)
        cdp = await pg.context.new_cdp_session(pg)
        await pg.evaluate(DRIVER, SHOTS)
        await pg.evaluate("t => window.__step(t)", 0.0)
        await pg.wait_for_timeout(800)
        for i in range(n):
            await pg.evaluate("t => window.__step(t)", i / 60)
            shot = await cdp.send("Page.captureScreenshot", {"format": "jpeg", "quality": 92})
            open(os.path.join(tmp, f"f{i:05d}.jpg"), "wb").write(base64.b64decode(shot["data"]))
        await b.close()
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-framerate", "60", "-i", os.path.join(tmp, "f%05d.jpg"), "-i", wav,
                    "-vf", f"scale={W}:{H}:flags=lanczos,format=yuv420p", "-t", f"{TOTAL + 0.5}",
                    "-c:v", "libx264", "-preset", "medium", "-crf", "14", "-r", "60", "-c:a", "pcm_s16le", out], check=True)
    shutil.rmtree(tmp)
    print(out)


if __name__ == "__main__":
    if sys.argv[1] == "audio":
        audio(sys.argv[2], sys.argv[3])
    else:
        asyncio.run(film(sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5]))
