# A picture from Rust in a Qt Quick window

Trial for #166, question 1: how does the ride's picture get into klang's window? Thrown
away once the engine shows its picture in klang. Not one of klang's crates, not part of its build.

```
 shared   wgpu draws on Qt's own Vulkan device ──► texture ──► Qt samples it in place
 linked   wgpu draws on its own device ──► memory both know ──► Qt's OpenGL samples it in place
 copied   wgpu draws on its own device ──► main memory ──► Qt uploads it (Vulkan or OpenGL)
```

## Result (23.12.2026)

Shared and copied work: Qt 6.12.1, wgpu 31, Mesa 26.3.3. Measured **without a graphics card**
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

## The linked way, on the RTX 3090 (23.12.2026)

Qt stays on OpenGL, wgpu keeps a Vulkan device of its own. The picture lies in memory both
know (`VK_KHR_external_memory_fd`, `GL_EXT_memory_object_fd`); two semaphores pass it to and
fro on the card (`src/link.rs`, `Bridge` in `src/pane.cpp`). NVIDIA 620.85.02, Wayland,
3840x2052, 6 s each, median (p99) in ms; two runs, copied one:

| | whole frame, triangle | lit room | Qt's render thread, triangle | lit room |
|---|---|---|---|---|
| linked | 8.32, 8.34 (10.7, 9.4) | 8.32, 8.34 (11.5, 8.9) | 0.09, 0.11 | 0.25, 0.16 |
| shared | 8.32, 8.34 (9.5, 15.2) | 8.33, 8.32 (8.8, 21.9) | 0.06, 0.06 | 0.11, 0.51 |
| copied | 61.7 (97.7) | 28.0 (60.8) | 17.5 | 15.4 |

- Linked is as fast as shared; both seem held by the screen (120 frames a second), so what
  each could do beyond that is not shown. Other programs used about a third of the card.
- The picture is right (screenshots), also while the window changes its size, hides and
  comes back.
- **Without a card it does not run:** llvmpipe's Vulkan (Mesa 26.3.3) cannot export the
  semaphores (`ERROR_INVALID_EXTERNAL_HANDLE`), the trial aborts. Copied runs there.
- wgpu makes its own device: the bounds check problem below does not arise, nor
  does klang's Qt change to Vulkan.
- Its render thread column holds Rust's part only, not OpenGL's two semaphore calls and the flush.
- It costs about 110 lines of C++ more, and the driver must have the extensions.

Not tried: Vulkan's validation layer with frames drawn (not installed there), AMD, Intel, two
cards in one machine (OpenGL and Vulkan must mean the same one: compare their UUIDs).
Known gaps: the image's queue family is not handed to `VK_QUEUE_FAMILY_EXTERNAL`, as the
spec asks; semaphores are destroyed without asking whether the card is done with them.

## Decision (owner, 23.12.2026)

**Shared.** One way with and without a card, so checks without a card test the way that is
used; linked would always need copied beside it. It is as fast as linked and needs less C++.
The price: all of klang moves to Vulkan. Linked stays the reserve should klang not run well
there on the owner's card (so far only this trial ran on it).

To solve in the engine, first of all: wgpu takes features of Qt's device for switched on that
are not (`robustBufferAccess2`, `robustImageAccess`), so its shaders lose their bounds checks
for buffers and images. Either wgpu keeps its checks, or wgpu makes the device and Qt adopts
it (`QQuickGraphicsDevice::fromDeviceObjects`; not tried).

Open: AMD, Intel, the validation layer on a real card, and a machine without any Vulkan: klang
must notice before its window opens and keep Qt on OpenGL; the ride then has no picture
unless wgpu draws with OpenGL.

What it brings into klang: about 150 lines of C++ (`src/pane.cpp` without linked), since
cxx-qt offers no scene graph, and `wgpu` as a dependency.
