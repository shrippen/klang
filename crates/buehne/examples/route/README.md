# Experiment: a way made from a song

Not for merging. Plan and findings: issue #166. The train no longer rides straight: the
song's course makes the way (turns, height, speed, bank, one leap), the land is built around it.

    beats.py  song.f32 -> beats.npy, bands.npz
    plan.py   -> frames.bin (60 a second), way.bin (every 2 m), things.bin, plan.png
    feed.py   -> feed.bin (what the ear hears)
    world.rs  the way -> heights and plants; route.rs, route.wgsl: scene, light, cameras
    page.py, page.html   video beside map and height profile

    ./make.sh <song> <work folder>        everything; needs numpy, matplotlib, ffmpeg with NVENC
    ROUTE=<work folder> route still window 1280 720 out 118 332

Made for one song, "Real Life (Angel)" by Elbow. Set by hand for it: the tempo in `beats.py`
(`bpm0`), the section names in `page.py`, the times of day in `route.rs`. Another song has
not been tried. The code ignores the rules of the repository.

![The whole ride](overview.jpg)
![The leap](leap.jpg)
