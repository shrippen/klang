MediaPipe's face models by Google, Apache License 2.0 (`LICENSE`), from
[face_landmarker.task](https://storage.googleapis.com/mediapipe-models/face_landmarker/face_landmarker/float16/1/face_landmarker.task)
(sha256 `64184e229b263107bc2b804c6625db1341ff2bb731874b0bcc2fe6544e0bc9ff`), converted from TFLite
to ONNX with tf2onnx 1.18.0, otherwise unchanged:

    python -m tf2onnx.convert --tflite <name>.tflite --opset 13 --output <name>.onnx

Converted anew on 01.01.2027, every step and weight is the same; the files' bytes may differ by
the order they are written in. `SHA256SUMS` holds the sums of the two files, and a test compares
them.

| File | What it does |
|---|---|
| `face_detector.onnx` | finds faces in a picture (BlazeFace, short range) |
| `face_landmarks_detector.onnx` | 478 points of one face (Face Mesh V2) |

`src/webcam/shape.rs` holds 33 points of MediaPipe's canonical face model with their weights
(`canonical_face_model.obj`, `geometry_pipeline_metadata_landmarks.pbtxt`, same licence).
