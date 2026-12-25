import json
import sys
import wave
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
CUES = json.loads((HERE / "cues.json").read_text())
RATE = 48000
LONG = 30 * RATE
LUCK = np.random.default_rng(20261225)
NAMES = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}


def pitch(name):
    flat = name[1] == "b"
    return 440 * 2 ** ((NAMES[name[0]] - flat + 12 * (int(name[-1]) + 1) - 69) / 12)


def ramp(size, attack, release):
    line = np.ones(size)
    first, last = int(attack * RATE), int(release * RATE)
    line[:first] = np.sin(np.linspace(0, np.pi / 2, first)) ** 2
    line[size - last:] *= np.cos(np.linspace(0, np.pi / 2, last)) ** 2
    return line


def wide(sound, pan=0.0):
    turn = (pan + 1) * np.pi / 4
    return np.stack([sound * np.cos(turn), sound * np.sin(turn)])


class Track:
    def __init__(self):
        self.sound = np.zeros((2, LONG + 6 * RATE))

    def put(self, when, sound, gain=1.0, pan=0.0):
        if sound.ndim == 1:
            sound = wide(sound, pan)
        start = int(round(when * RATE))
        stop = min(self.sound.shape[1], start + sound.shape[1])
        self.sound[:, start:stop] += sound[:, : stop - start] * gain


def room(seconds, dark, seed):
    size = int(seconds * RATE)
    time = np.arange(size) / RATE
    noise = np.random.default_rng(seed).normal(size=(2, size))
    spectrum = np.fft.rfft(noise)
    hertz = np.fft.rfftfreq(size, 1 / RATE)
    bright = np.fft.irfft(spectrum / (1 + (hertz / dark) ** 2) * (hertz > 120), size)
    dull = np.fft.irfft(spectrum / (1 + (hertz / (dark / 5)) ** 2) * (hertz > 120), size)
    tail = bright * np.exp(-time * 13 / seconds) + dull * np.exp(-time * 6.5 / seconds) * 1.3
    tail *= np.minimum(1, time / 0.012)
    return tail / np.sqrt((tail**2).sum(axis=1, keepdims=True))


def echo(sound, tail):
    size = sound.shape[1] + tail.shape[1]
    return np.fft.irfft(np.fft.rfft(sound, size) * np.fft.rfft(tail, size), size)[:, : sound.shape[1]]


def shaped(seconds, mask, level, stereo=True):
    size = int(seconds * RATE)
    block, hop = 2048, 512
    window = np.hanning(block)
    hertz = np.fft.rfftfreq(block, 1 / RATE)
    out = np.zeros((2, size + 2 * block))
    for channel in range(2):
        noise = LUCK.normal(size=size + 2 * block)
        for start in range(0, size + block, hop):
            part = start / RATE / seconds
            piece = np.fft.irfft(np.fft.rfft(noise[start : start + block] * window) * mask(hertz, min(1, part)), block)
            out[channel, start : start + block] += piece * window
    out = out[:, :size]
    line = level(np.arange(size) / size)
    out = out / (np.abs(out).max() + 1e-9) * line
    return out if stereo else out[0]


def band(center, spread):
    return lambda hertz, part: np.exp(-((np.log2((hertz + 1) / center(part)) / spread) ** 2))


def felt(name, seconds=2.6, soft=1.0):
    size = int(seconds * RATE)
    time = np.arange(size) / RATE
    base = pitch(name)
    out = np.zeros(size)
    for number in range(1, 13):
        hertz = base * number * np.sqrt(1 + 0.00035 * number**2)
        if hertz > 15000:
            break
        weight = np.exp(-number * 0.62 * soft) * (1 if number % 2 else 0.8)
        for tune in (-0.6, 0.5):
            out += weight * np.sin(2 * np.pi * (hertz + tune) * time + number) * np.exp(-time * (1.3 + 0.75 * number) * (base / 330) ** 0.35)
    knock = LUCK.normal(size=size) * np.exp(-time * 260)
    knock = np.convolve(knock, np.ones(24) / 24, "same")
    out = out + knock * 0.35
    return out * ramp(size, 0.003, 0.08) / 2.2


def bell(name, seconds=3.0):
    size = int(seconds * RATE)
    time = np.arange(size) / RATE
    base = pitch(name)
    parts = [(1, 1, 1.1), (2.001, 0.32, 1.9), (3.01, 0.12, 3.0), (5.43, 0.07, 6), (8.2, 0.03, 9)]
    return sum(w * np.sin(2 * np.pi * base * r * time) * np.exp(-time * d) for r, w, d in parts) * ramp(size, 0.006, 0.2) * 0.6


def pad(names, seconds, attack=0.5, release=0.6, bright=lambda part: 1100):
    size = int(seconds * RATE)
    time = np.arange(size) / RATE
    cut = bright(np.arange(size) / size) * np.ones(size)
    out = np.zeros((2, size))
    for name in names:
        base = pitch(name)
        for voice in range(5):
            tune = 2 ** ((voice - 2) * 6.5 / 1200)
            pan = (voice - 2) / 2.6
            start = LUCK.random() * 6.28
            wave_ = np.zeros(size)
            for number in range(1, 22):
                hertz = base * tune * number
                if hertz > 9000:
                    break
                wave_ += np.sin(2 * np.pi * hertz * time + start * number) / number / (1 + (hertz / cut) ** 4) ** 0.5
            out += wide(wave_, pan)
    return out * ramp(size, attack, release) / (len(names) * 4.2)


def deep(name, seconds, drive=1.6):
    size = int(seconds * RATE)
    time = np.arange(size) / RATE
    base = pitch(name)
    tone = np.sin(2 * np.pi * base * time) + 0.35 * np.sin(4 * np.pi * base * time) * np.exp(-time * 5) + 0.16 * np.sin(6 * np.pi * base * time) * np.exp(-time * 9)
    return np.tanh(tone * drive) / drive * ramp(size, 0.006, min(0.12, seconds / 3))


def drum(low=44, high=170, seconds=0.42, click=0.25):
    size = int(seconds * RATE)
    time = np.arange(size) / RATE
    hertz = low + (high - low) * np.exp(-time * 34)
    body = np.sin(2 * np.pi * np.cumsum(hertz) / RATE) * np.exp(-time * 8.5)
    body += LUCK.normal(size=size) * np.exp(-time * 420) * click
    return np.tanh(body * 1.7) / 1.2 * ramp(size, 0.0008, 0.05)


def snap():
    seconds = 0.3
    size = int(seconds * RATE)
    time = np.arange(size) / RATE
    hits = sum(np.where(time >= late, np.exp(-(time - late) * fall), 0) * gain for late, fall, gain in ((0, 240, 0.6), (0.011, 240, 0.7), (0.023, 24, 0.8)))
    return shaped(seconds, band(lambda part: 1900, 0.95), lambda part: 1) * hits


def tick(fall=130, center=9000):
    return shaped(0.09, band(lambda part: center, 0.6), lambda part: np.exp(-part * 0.09 * fall) * np.minimum(1, part * 90), stereo=False)


def key(weight=1.0):
    size = int(0.16 * RATE)
    time = np.arange(size) / RATE
    body = np.sin(2 * np.pi * (178 + 24 * LUCK.random()) * time) * np.exp(-time * 60) * 0.8
    body += np.sin(2 * np.pi * (1250 + 260 * LUCK.random()) * time) * np.exp(-time * 190) * 0.22
    snap_ = np.convolve(LUCK.normal(size=size), np.ones(4) / 4, "same") * np.exp(-time * 330) * 0.55
    lift = np.convolve(LUCK.normal(size=size), np.ones(5) / 5, "same") * np.exp(-np.abs(time - 0.066) * 620) * 0.14
    return (body * weight + snap_ + lift) * ramp(size, 0.0006, 0.03)


def boom(seconds=2.6, low=31):
    size = int(seconds * RATE)
    time = np.arange(size) / RATE
    hertz = low + 48 * np.exp(-time * 9)
    return np.tanh(np.sin(2 * np.pi * np.cumsum(hertz) / RATE) * np.exp(-time * 1.7) * 1.9) / 1.4 * ramp(size, 0.002, 0.3)


def whoosh(seconds, low, high, peak=0.7):
    rise = lambda part: np.where(part < peak, (part / peak) ** 2.4, ((1 - part) / (1 - peak)).clip(0) ** 1.6)
    return shaped(seconds, band(lambda part: low * (high / low) ** part, 0.85), rise)


def opening(music, bells, effects):
    lamp = CUES["lamp"]
    effects.put(lamp, tick(160, 5200), 0.24)
    bells.put(lamp, bell("A5"), 0.30, -0.35)
    bells.put(lamp + 0.01, bell("D5"), 0.18, -0.2)
    music.put(0, pad(["D2", "A2"], 6.2, 1.4, 0.35, lambda part: 260 + 420 * part), 0.36)
    music.put(2.2, pad(["F3", "C4", "E4"], 2.1, 0.9, 0.7, lambda part: 700 + 900 * part), 0.17)
    music.put(4, pad(["Bb2", "F3", "D4", "A4"], 2.05, 0.35, 0.3, lambda part: 1500), 0.21)
    for when, name in ((1.0, "D4"), (1.5, "A4"), (2.0, "F4")):
        bells.put(when, felt(name, 2.6), 0.24, 0.1)
    climb = ["D4", "F4", "A4", "C5", "E5", "F5", "A5", "C6", "E6"]
    for i, name in enumerate(climb):
        bells.put(2.5 + i * 0.1875 * (1 - i * 0.012), felt(name, 2.2, 1.1), 0.17 + 0.012 * i, -0.55 + i * 0.14)
    effects.put(2.3, whoosh(2.1, 500, 6000, 0.86), 0.045)
    effects.put(4, boom(2.2), 0.34)
    for name in ("Bb3", "D4", "F4", "A4"):
        bells.put(4, felt(name, 3), 0.2, LUCK.random() - 0.5)
    bells.put(4.75, felt("C5", 2), 0.2, 0.2)
    bells.put(5.0, felt("D5", 2), 0.22, 0.2)


def typing(music, effects, name, drone):
    cue = CUES[name]
    for when in cue["presses"]:
        effects.put(when, key(0.8 + 0.3 * LUCK.random()), 0.34 + 0.06 * LUCK.random(), 0.16 * LUCK.random() - 0.08)
    effects.put(cue["enter"], key(1.7), 0.66)
    effects.put(cue["enter"], drum(52, 130, 0.4, 0.1), 0.42)
    music.put(cue["presses"][0] - 0.12, pad([drone], cue["enter"] - cue["presses"][0] + 0.2, 0.3, 0.1, lambda part: 320), 0.2)


def build(music, bells, bass, drums, effects):
    effects.put(8, boom(1.6, 36), 0.42)
    chords = [["D3", "A3", "E4"], ["D3", "A3", "F4"], ["Bb2", "F3", "D4", "A4"], ["C3", "G3", "E4", "Bb4"]]
    for i, names in enumerate(chords):
        music.put(8 + i, pad(names, 1.02, 0.05, 0.04, lambda part, i=i: 420 * 2 ** (i * 0.72 + part * 0.7)), 0.2 + 0.03 * i)
    pulse = ["D2", "D2", "Bb1", "C2"]
    for i in range(30):
        when = 8 + i * 0.125
        bass.put(when, deep(pulse[i // 8], 0.11, 2.2), 0.16 + 0.006 * i)
    line = ["D4", "A4", "E5", "A4", "F5", "A4", "E5", "C5", "D4", "A4", "F5", "A4", "G5", "A4", "F5", "D5", "D4", "Bb4", "F5", "D5", "A5", "F5", "D5", "Bb4", "E4", "C5", "G5", "E5", "Bb5", "G5"]
    for i, name in enumerate(line):
        bells.put(8 + i * 0.125, felt(name, 0.9, 1.25), 0.1 + 0.004 * i, 0.5 * np.sin(i * 1.3))
    for i in range(6):
        drums.put(8 + i * 0.5, drum(46, 140, 0.35, 0.12), 0.38)
    for i in range(12):
        drums.put(11 + i * 0.0625, tick(90, 6000 + i * 260), 0.05 + 0.011 * i, 0.4 * (-1) ** i)
    effects.put(9.6, whoosh(2.2, 260, 9500, 0.97), 0.13)


VOICES = [(12, ["F3", "A3", "C4", "G4"], "F1"), (14, ["E3", "G3", "C4", "D4"], "C2"), (16, ["F3", "A3", "D4", "E4"], "D2"), (18, ["D3", "F3", "Bb3", "A4"], "Bb1")]
HOOKS = [["C5", "F5", "G5", "A5", "G5", "F5", "C5"], ["C5", "E5", "G5", "D6", "C6", "G5", "E5"], ["D5", "F5", "A5", "E6", "D6", "A5", "F5"], ["D5", "F5", "Bb5", "C6", "A5", "F5", "D5"]]
STEPS = [0, 3, 6, 8, 10, 13, 14]


def drop(music, bells, bass, drums, effects):
    effects.put(12, boom(2.8), 0.62)
    effects.put(12, shaped(1.8, band(lambda part: 5200 * 0.4**part, 1.5), lambda part: np.exp(-part * 6)), 0.2)
    for (start, names, low), hook in zip(VOICES, HOOKS):
        music.put(start, pad(names, 2.06, 0.02, 0.06, lambda part: 2600 - 900 * part), 0.27)
        for step, name in zip(STEPS, hook):
            bells.put(start + step * 0.125, felt(name, 1.5, 0.85), 0.26, 0.35 * np.sin(step))
        for step, size in ((0, 0.34), (3, 0.22), (6, 0.3), (10, 0.34), (13, 0.22)):
            bass.put(start + step * 0.125, deep(low, size, 2.4), 0.46)
        for name in names:
            bells.put(start, felt(name, 2, 0.9), 0.13, LUCK.random() - 0.5)
    for beat in range(16):
        when = 12 + beat * 0.5
        drums.put(when, drum(), 0.62)
        if beat % 2:
            drums.put(when, snap(), 0.36)
        for sixteenth in range(4):
            loud = (0.055, 0.03, 0.1, 0.04)[sixteenth]
            drums.put(when + sixteenth * 0.125, tick(70 if sixteenth == 2 else 150, 9500), loud, 0.3)
    for i, when in enumerate(CUES["windows"]):
        effects.put(when - 0.34, whoosh(0.62, 700, 3800, 0.62), 0.16)
        effects.put(when + 0.02, drum(62, 150, 0.22, 0.05), 0.3, (-0.5, 0.5, 0)[i])
    for i, when in enumerate(CUES["shut"]):
        effects.put(when, tick(210, 3200 + 170 * (i % 7)), 0.15, -0.65 + 0.03 * i)
        effects.put(when, drum(190, 420, 0.06, 0.1), 0.07, -0.65)
    for when in (18.75, 19.375):
        effects.put(when - 0.2, whoosh(0.4, 900, 5200, 0.6), 0.13)


def cuts(music, bells, bass, drums, effects):
    chords = [(20, ["A2", "F3", "C4", "F4"], "A1"), (20.5, ["Bb2", "F3", "D4", "F4"], "Bb1"), (21, ["C3", "G3", "E4", "G4"], "C2")]
    for when, names, low in chords:
        music.put(when, pad(names, 0.4, 0.004, 0.12, lambda part: 3400 - 1800 * part), 0.36)
        bass.put(when, deep(low, 0.36, 2.6), 0.52)
        drums.put(when, drum(), 0.7)
        drums.put(when, snap(), 0.3)
        drums.put(when + 0.25, drum(60, 150, 0.2, 0.1), 0.3)
        for name in names[1:]:
            bells.put(when, felt(name[:-1] + str(int(name[-1]) + 1), 1.2, 0.8), 0.17, LUCK.random() - 0.5)
    effects.put(21.5, boom(2.4), 0.6)
    drums.put(21.5, drum(40, 190, 0.6), 0.66)
    for name in ("D3", "A3", "D4", "F4", "A4"):
        bells.put(21.5, felt(name, 3.2, 0.9), 0.22, LUCK.random() - 0.5)


def burning(music, bells, effects):
    start = CUES["burn"]
    effects.put(start, boom(2.8, 34), 0.46)
    effects.put(start, shaped(3.1, band(lambda part: 900 * 5.5**part, 1.15), lambda part: np.minimum(1, part * 9) * (1 - part) ** 1.7), 0.13)
    for _ in range(230):
        part = LUCK.beta(1.5, 2.4)
        effects.put(start + 0.05 + part * 2.5, tick(260 + 500 * LUCK.random(), 2600 + 6500 * LUCK.random()), 0.02 + 0.075 * LUCK.random() ** 3, 1.6 * LUCK.random() - 0.8)
    music.put(start, pad(["Bb2", "F3", "C4", "D4"], 2.9, 0.5, 1.3, lambda part: 1500 * (1 - part) + 320), 0.27)
    for i, name in enumerate(["D6", "C6", "A5", "F5", "D5", "C5"]):
        bells.put(24.0 + i * 0.25, felt(name, 2.4, 1.2), 0.15 - 0.012 * i, 0.6 - i * 0.2)
    for name in ("Bb3", "F4", "D5"):
        bells.put(24.75, felt(name, 2.8), 0.2, LUCK.random() - 0.5)


def ending(music, bells, effects):
    last = CUES["last"]
    effects.put(last, tick(160, 5200), 0.24)
    bells.put(last, bell("A5"), 0.30)
    bells.put(last + 0.01, bell("C5"), 0.18)
    effects.put(last, boom(2.6, 38), 0.3)
    music.put(last, pad(["F2", "C3", "A3", "G4"], 3.1, 0.25, 0.9, lambda part: 1300 - 700 * part), 0.3)
    for when, name in ((0, "F3"), (0, "C4"), (0, "A4"), (0.5, "C5"), (0.75, "G5"), (1.0, "F5"), (1.5, "C5"), (2.0, "A4"), (2.5, "F4")):
        bells.put(last + when, felt(name, 3), 0.23, 0.3 * np.sin(when * 5))
    effects.put(CUES["out"], key(0.7), 0.3)


def duck(sound, times, amount):
    line = np.ones(sound.shape[1])
    time = np.arange(sound.shape[1]) / RATE
    for when in times:
        near = (time >= when) & (time < when + 0.4)
        line[near] = np.minimum(line[near], 1 - amount * (1 - (time[near] - when) / 0.4) ** 2)
    return sound * line


def balance(sound):
    size = sound.shape[1]
    hertz = np.fft.rfftfreq(size, 1 / RATE)
    points = [(10, -40), (24, -18), (34, -6), (50, -3), (80, -1.5), (200, -1), (500, 0), (1500, 1.5), (3000, 5), (6000, 8.5), (12000, 9), (20000, 4), (24000, -20)]
    marks, levels = zip(*points)
    gain = 10 ** (np.interp(np.log(np.maximum(hertz, 1)), np.log(marks), levels) / 20)
    return np.fft.irfft(np.fft.rfft(sound) * gain, size)


def main():
    out = Path(sys.argv[1])
    tracks = {name: Track() for name in ("music", "bells", "bass", "drums", "effects")}
    music, bells, bass, drums, effects = tracks.values()
    opening(music, bells, effects)
    typing(music, effects, "mayfly up", "D2")
    build(music, bells, bass, drums, effects)
    drop(music, bells, bass, drums, effects)
    cuts(music, bells, bass, drums, effects)
    typing(music, effects, "mayfly burn", "D2")
    burning(music, bells, effects)
    ending(music, bells, effects)

    beats = [12 + i * 0.5 for i in range(16)] + [8 + i * 0.5 for i in range(6)]
    music.sound = duck(music.sound, beats, 0.5)
    bass.sound = duck(bass.sound, beats, 0.35)
    hall, small = room(3.4, 5200, 1), room(0.7, 7000, 2)
    sends = music.sound * 0.3 + bells.sound * 0.55 + effects.sound * 0.32 + drums.sound * 0.05
    mix = sum(track.sound for track in tracks.values()) + echo(sends, hall) * 0.42 + echo(drums.sound * 0.3 + effects.sound * 0.25, small) * 0.3
    time = np.arange(mix.shape[1]) / RATE
    hush = np.interp(time, [0, 7.96, 7.985, 8, 11.8, 11.86, 11.985, 12, 29.55, 30], [1, 1, 0.2, 1, 1, 0.06, 0.06, 1, 1, 0])
    mix = (balance(mix) * hush)[:, :LONG]
    mix = np.tanh(mix / np.abs(mix).max() * 1.9)
    mix *= 0.79 / np.abs(mix).max()
    with wave.open(str(out), "wb") as file:
        file.setnchannels(2)
        file.setsampwidth(2)
        file.setframerate(RATE)
        file.writeframes((mix.T * 32767).astype("<i2").tobytes())


if __name__ == "__main__":
    main()
