MediaPipe's face models by Google, Apache License 2.0 (`LICENSE`), from
[face_landmarker.task](https://storage.googleapis.com/mediapipe-models/face_landmarker/face_landmarker/float16/1/face_landmarker.task)
(sha256 `64184e22…4e0bc9ff`), converted from TFLite to ONNX (opset 13) with tf2onnx, otherwise
unchanged:

| File | What it does |
|---|---|
| `face_detector.onnx` | finds faces in a picture (BlazeFace, short range) |
| `face_landmarks_detector.onnx` | 478 points of one face (Face Mesh V2) |

`src/webcam/shape.rs` holds 33 points of MediaPipe's canonical face model with their weights
(`canonical_face_model.obj`, `geometry_pipeline_metadata_landmarks.pbtxt`, same licence).
