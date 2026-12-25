#!/bin/sh
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
out="$here/../out/film"
site="$here/../site/public/film"
poster=24.4
mkdir -p "$out" "$site"

if [ "${1:-}" != encode ]; then
    python3 "$here/sound.py" "$out/sound.wav" &
    sound=$!
    node "$here/render.mjs" --samples=32 --lanes=4
    wait "$sound"
fi

encode() {
    target=$1
    pixels=$2
    shift 2
    SVT_LOG=1 ffmpeg -v error -y -f concat -i "$out/parts.txt" -i "$out/sound.wav" -map 0:v -map 1:a \
        -vf "scale=out_color_matrix=bt709:out_range=tv,format=$pixels" \
        -colorspace bt709 -color_primaries bt709 -color_trc bt709 "$@" -map_metadata -1 "$target"
}

encode "$out/mayfly-full.mp4" yuv420p -c:v libx264 -preset medium -tune film -crf 17 -profile:v high -c:a aac -b:a 256k -movflags +faststart &
full=$!
encode "$site/mayfly.mp4" yuv420p -c:v libx264 -preset slow -crf 27 -profile:v high -c:a aac -b:a 160k -movflags +faststart &
wide=$!
encode "$site/mayfly.webm" yuv420p10le -c:v libsvtav1 -preset 5 -crf 42 -g 300 -c:a libopus -b:a 112k &
small=$!
wait "$full"
wait "$wide"
wait "$small"
ffmpeg -v error -y -ss "$poster" -i "$out/mayfly-full.mp4" -frames:v 1 -q:v 5 -map_metadata -1 "$site/poster.jpg"
