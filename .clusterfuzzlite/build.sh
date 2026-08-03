#!/bin/bash -eu

cd $SRC

cargo build --release

cd fuzz
cargo +nightly fuzz build --release

for fuzzer in target/x86_64-unknown-linux-gnu/release/decode_fuzzer \
              target/x86_64-unknown-linux-gnu/release/pipeline_fuzzer; do
    if [ -f "$fuzzer" ]; then
        cp "$fuzzer" "$OUT/"
    fi
done

if [ -d "$SRC/fuzz/corpus" ]; then
    for target_dir in $SRC/fuzz/corpus/*/; do
        target_name=$(basename "$target_dir")
        if [ -d "$target_dir" ]; then
            zip -j "$OUT/${target_name}_seed_corpus.zip" "$target_dir"/* 2>/dev/null || true
        fi
    done
fi
