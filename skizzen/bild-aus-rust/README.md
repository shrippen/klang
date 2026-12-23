# A picture from Rust in a Qt Quick window

Trial for #166, question 1: how does the ride's picture get into klang's window? Thrown
away once the way is chosen. Not one of klang's crates, not part of its build.

```
 shared   wgpu draws on Qt's own Vulkan device ──► texture ──► Qt samples it in place
 copied   wgpu draws on its own device ──► main memory ──► Qt uploads it (Vulkan or OpenGL)
```

## Result (23.12.2026)

Both ways work: Qt 6.12.1, wgpu 31, Mesa 26.3.3. Measured **without a graphics card**
(llvmpipe, 4 threads), 2560x1440, medians in ms:

| | what Rust and the copy cost Qt's render thread, triangle | the same, lit room |
|---|---|---|
| shared | 0.16 | 0.31 |
| copied | 5.71 | 825 |

- Copied, the render thread waits until the card is done (room: 820 of the 825 ms are
  the drawing, slow without a card). The way itself costs about 4 ms here (triangle: 5.71
  less 1.85 of drawing), Qt's upload not counted.
- Qt holds the window's main thread meanwhile: copied, the wait stalls input and QML too.
- The whole frame is no better shared than copied here: 25.5 against 20.8 ms (triangle),
  724 against 843 ms (room, only 18 frames). Without a card everything is drawn by the
  same four threads, and Qt runs on Vulkan in one case, on OpenGL in the other.
- So these numbers show what each way costs beside the drawing, not how fast a scene is.

On the owner's **RTX 3090** (`./run.sh screen`, Wayland, NVIDIA 620.85.02, the card about
49 % busy with other programs), drawn 3840x2118 (first run 3840x2255), median (p99) in ms:

| | whole frame | Qt's render thread | card |
|---|---|---|---|
| shared, triangle | 16.64 (22.70) | 0.16 (0.79) | 0.02 |
| shared, lit room | 16.60 (21.47) | 0.25 (1.29) | 1.51 |
| copied, triangle | 92.84 (127.29) | 34.57 (54.54) | 0.02 |
| copied, lit room | 43.82 (76.35) | 23.45 (48.19) | 2.59 |

- Shared holds about 60 frames a second, probably the screen's pace. Some frames come
  late, with the triangle as with the room: the scene is not the cause.
- Copied reaches 11 to 23 frames a second at this size. Why the triangle is slower than
  the room is not known.

Checked besides:

- Vulkan's validation layer reports nothing on the shared way, also while the window
  changes its size, hides and comes back. It found one bug: wgpu does not know of
  Qt's frames and freed a texture Qt still read. Old textures now live four frames longer.
- Shared needs Qt on Vulkan; klang uses Qt's choice today, OpenGL on Linux. The player and
  all 34 modes open on Vulkan too, and their screenshots look the same.

## Proposal

Shared. Copied only where Qt has no Vulkan, and then with a smaller picture and fewer
frames: at the window's full size it is too slow.

Open until tried: validation, resizing and hiding on the NVIDIA driver, a machine without any Vulkan (wgpu would
have to draw with OpenGL), and Qt's own Vulkan start failing (klang must notice before its
window opens). Not tried: sharing a texture between Vulkan and an OpenGL Qt.

To solve before the engine grows: wgpu takes features of Qt's device for switched on that
are not (`robustBufferAccess2`, `robustImageAccess`), and then leaves out its shaders'
bounds checks for buffers and images.
Harmless in the trial. Either wgpu keeps its checks, or wgpu makes the device and Qt adopts
it (`QQuickGraphicsDevice::fromDeviceObjects`; not tried).

What it brings into klang: about 150 lines of C++ (`src/pane.cpp`), since cxx-qt offers no
scene graph, and `wgpu` as a dependency.
