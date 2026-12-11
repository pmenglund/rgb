"""Exercise a real cartridge using only Joypad edges, then compare the published state."""
from pathlib import Path
import hashlib
import json
import struct
import sys
import wave
import zlib

import numpy as np
from pyboy import PyBoy

BUTTONS = ("right","left","up","down","a","b","select","start")
OUT = Path("target/lost-raven")


def png(path, rgb):
    def block(key, data):
        return struct.pack(">I",len(data))+key+data+struct.pack(">I", zlib.crc32(key+data))
    data = b"".join(b"\x00"+row.tobytes() for row in rgb)
    path.write_bytes(b"\x89PNG\r\n\x1a\n"+block(b"IHDR",struct.pack(">IIBBBBB",rgb.shape[1],rgb.shape[0],8,2,0,0,0))
                     +block(b"IDAT",zlib.compress(data))+block(b"IEND",b""))


def replay(name):
    rom = OUT/"lost-raven.gbc"
    data = (OUT/f"{name}.route").read_bytes()
    p = PyBoy(str(rom),window="null",sound_emulated=True,sound_volume=0,log_level="ERROR")
    p.set_emulation_speed(0)
    for _ in range(200):
        p.tick(1,True,True)
        if p.memory[0xc211] == 82 and p.memory[0xc200] == 0:
            break
    else:
        raise AssertionError("title did not start")
    dest = OUT/name
    dest.mkdir(exist_ok=True)
    def snap(label):
        rgb = p.screen.ndarray[:,:,:3]
        png(dest/f"{label}.png",rgb.repeat(3,axis=0).repeat(3,axis=1))
        (dest/f"{label}.rgb").write_bytes(rgb.tobytes())
    snap("title")
    prev = 0
    seq = p.memory[0xc211]
    assert seq and not p.memory[0xc2ff]
    count = {}
    peaks = {}
    pcm = {}
    samples = {}
    frames = 0
    reset_ticks = 0
    for tick in range(len(data)//18):
        mask, *expected = data[18*tick:18*tick+18]
        mode,r,n,x,y,h,l,runes,check,cont,t = expected[:11]
        for i,key in enumerate(BUTTONS):
            if (mask^prev)&(1<<i):
                (p.button_press if mask&(1<<i) else p.button_release)(key)
        prev = mask
        parts = ((runes >> (2*r))&3).bit_count()
        label = f"{mode}-{r}-{n}-{parts}"
        for _ in range(6):
            p.tick(1,True,True)
            frames += 1
            audio = p.sound.ndarray
            if p.memory[0xc211] != seq:
                break
        actual = list(p.memory[0xc200:0xc211])
        if actual!=expected or p.memory[0xc211]!=(seq+1)&255 or p.memory[0xc2ff]:
            snap("error")
            raise AssertionError(f"{name} tick {tick} mask {mask} PC {p.register_file.PC:04x} expected {expected} got {actual} seq {seq}->{p.memory[0xc211]}")
        seq = p.memory[0xc211]
        count[label] = count.get(label,0)+1
        if mode==2 and cont and reset_ticks<200:
            # The retry route waits at the entrance for more than one bar.
            # Pulse 1 and wave carry the tune. Harmony and drums must be off.
            assert p.memory[0xff12]&0xf8 and p.memory[0xff1a]&0x80
            assert (p.memory[0xff17],p.memory[0xff21]) == (0,0)
            reset_ticks += 1
        if count[label] == {1:12,3:8,4:157}.get(mode,40):
            snap(label)
        key = f"{mode}-{r}-{parts}"
        if mode in (2,3,4) and samples.get(key,0)<220:
            samples[key] = samples.get(key,0)+1
            peaks[key] = max(peaks.get(key,0),int(np.abs(audio.astype(np.int16)).max()))
            pcm.setdefault(key,bytearray()).extend((audio.astype("<i2")*256).tobytes())
    for key,buf in pcm.items():
        if key.startswith("3-"):
            assert not any(buf[-3200:]), "pause did not silence the APU"
        elif not peaks[key]:
            raise AssertionError(f"silent {key}")
    assert reset_ticks == (200 if name=="retry" else 0)
    report = dict(reset_ticks=reset_ticks, rom_sha256=hashlib.sha256(rom.read_bytes()).hexdigest(), ticks=len(data)//18,
                  frames=frames, peaks=peaks, final=expected, sample_rate=p.sound.sample_rate)
    (dest/"pyboy.json").write_text(json.dumps(report,indent=2)+"\n")
    with wave.open(str(dest/"pyboy.wav"),"wb") as wav:
        wav.setparams((2,2,p.sound.sample_rate,0,"NONE",""))
        for k,buf in pcm.items():
            if not k.startswith("3-"):
                wav.writeframes(buf)
    p.stop(False)
    print(name, report,flush=True)


if __name__ == "__main__":
    for route in sys.argv[1:]:
        replay(route)
