#!/bin/sh
# Coverage floors: 90 % of lines in all, 85 % per crate.
set -eu
cd "$(dirname "$0")/.."
cargo llvm-cov --workspace --json --summary-only --output-path target/cover.json >/dev/null
jq -r --arg root "$PWD/crates/" '
  .data[0] as $d
  | ([$d.files[] | {crate: (.filename | ltrimstr($root) | split("/")[0]), c: .summary.lines.covered, n: .summary.lines.count}]
     | group_by(.crate)
     | map({crate: .[0].crate, p: ((map(.c) | add) * 100 / ((map(.n) | add) | if . == 0 then 1 else . end))})
     | map(select(.p < 85) | "\(.crate) \(.p | floor) % < 85 %")[]),
    (if $d.totals.lines.percent < 90 then "all \($d.totals.lines.percent | floor) % < 90 %" else empty end)
' target/cover.json | { if read -r l; then echo "$l"; cat; exit 1; fi; }
