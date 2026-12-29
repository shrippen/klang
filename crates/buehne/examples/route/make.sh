#!/usr/bin/env bash
# Song -> beats -> way -> video and page. Usage: make.sh <song file> <work folder>
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
song=$(realpath "$1"); mkdir -p "$2/page" "$2/seg"; cd "$2"
export ROUTE=$PWD

ffmpeg -v error -y -i "$song" -ac 1 -ar 44100 -f f32le song.f32
for step in beats plan feed page; do python3 "$here/$step.py"; done
cp "$here/page.html" page/index.html

cargo build --release --manifest-path "$here/../../Cargo.toml" --example route --target-dir "$ROUTE/target"
seconds=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$song" | cut -d. -f1)

part() { # eye width height number from seconds
    target/release/examples/route video "$1" "$5" "$6" "$2" "$3" 60 |
        ffmpeg -v error -y -f rawvideo -pix_fmt rgba -s "$2x$3" -r 60 -i - \
            -c:v h264_nvenc -preset p5 -cq 24 -g 60 -pix_fmt yuv420p "seg/$1-$4.ts"
}
fifth=$((seconds / 5)); half=$((seconds / 2)); jobs=()
for i in 0 1 2 3 4; do
    part window 1920 1080 $i $((i * fifth)) $((i == 4 ? seconds - 4 * fifth : fifth)) & jobs+=($!)
done
for i in 0 1; do
    part ahead 960 540 $i $((i * half)) $((i == 1 ? seconds - half : half)) & jobs+=($!)
done
for job in "${jobs[@]}"; do wait "$job"; done

ffmpeg -v error -y -i "concat:$(ls seg/window-*.ts | paste -sd'|')" -i "$song" -map 0:v -map 1:a \
    -c:v copy -c:a aac -b:a 256k -shortest -movflags +faststart page/fenster.mp4
ffmpeg -v error -y -i "concat:$(ls seg/ahead-*.ts | paste -sd'|')" -c copy -movflags +faststart page/vorn.mp4
echo "$ROUTE/page/index.html"
