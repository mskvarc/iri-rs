#!/usr/bin/env bash
# Downloads the lists of real-world identifiers that tests/conformance/lists.rs reads into tests/corpus/urls, which is
# not in the repository. sources.md says what each list is.
set -euo pipefail

ada=https://raw.githubusercontent.com/ada-url/url-various-datasets/96a6fdd1e36a98904025ed5d1efd5ac9375bc18c
oxiri=https://raw.githubusercontent.com/oxigraph/oxiri/7c0b88d0bc380e61eb251ac8c66d085b40b8081d
wikipedia=https://dumps.wikimedia.org/jawiki/latest/jawiki-latest-all-titles-in-ns0.gz
dir="$(cd "$(dirname "$0")" && pwd)/urls"
mkdir -p "$dir"

while read -r sum name url; do
  if [ ! -f "$dir/$name" ] || ! echo "$sum  $dir/$name" | shasum -a 256 -c --status; then
    curl -fsSL --retry 3 -o "$dir/$name" "$url"
  fi
  echo "$sum  $dir/$name" | shasum -a 256 -c
done <<LISTS
b11a9be08fc3065413e60b1bcddcb2b50ee0eb4923158d1a1a9e251cf89970d3 top100.txt $ada/top100/top100.txt
7b1074fe663a8544784fd5f390fbe18bdff7b4cc3ba45c6081deb2619e3c8544 wikipedia_100k.txt $ada/wikipedia/wikipedia_100k.txt
0f797f595c07ba9e7b7ca9df88ee14053791e336883d286239a9cc54285d4963 linux_files.txt $ada/files/linux_files.txt
34f72b5869af1a2305e5998a94de36da28d0f17e565e2e53509878d39d0135f2 kasztp.txt $ada/others/kasztp.txt
5c9bb6085e1b44de2cf0ae516b46e7dc2c2578f19df68421cf5b449375581e44 relative_urls_cc_10k.csv $oxiri/benches/relative_urls_cc_10k.csv
LISTS

# Wikipedia replaces this dump in place, so it has no checksum. The first line names the column, and each other line is
# the title of an article, which its IRI ends with.
if [ ! -f "$dir/jawiki.txt" ]; then
  curl -fsSL --retry 3 "$wikipedia" | gunzip -c | LC_ALL=C sed -e 1d -e 's|^|https://ja.wikipedia.org/wiki/|' >"$dir/jawiki.txt.part"
  mv "$dir/jawiki.txt.part" "$dir/jawiki.txt"
fi
echo "$dir/jawiki.txt: $(wc -l <"$dir/jawiki.txt") IRIs"
