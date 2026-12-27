#!/usr/bin/env bash
# Downloads the inputs that OSS-Fuzz has found for the URL parser of ada into the directory named, as seeds for the
# targets here. OSS-Fuzz replaces the archive as its fuzzers run, so it has no checksum.
#
#     fuzz/fetch-seeds.sh fuzz/seeds
set -euo pipefail

seeds=https://storage.googleapis.com/ada-url-backup.clusterfuzz-external.appspot.com/corpus/libFuzzer/ada-url_parse/public.zip
archive="$(mktemp)"
trap 'rm -f "$archive"' EXIT

mkdir -p "$1"
curl -fsSL --retry 3 -o "$archive" "$seeds"
unzip -oq "$archive" -d "$1"
echo "$1: $(find "$1" -type f | wc -l) seeds"
