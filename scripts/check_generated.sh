#!/usr/bin/env bash
# Run every generator and fail when the working tree differs afterwards, anywhere:
# packs, datasets and test sources alike.
# Run it on a committed tree; needs python3 and cargo (rustfmt).
set -euo pipefail
cd "$(dirname "$0")/.."

# scripts/gen_familienhaus_de.py is left out on purpose: tests/datasets/familienhaus_de
# has been edited by hand since and the generator no longer reproduces it.
generators=(
  scripts/lang_packs/generate.py
  scripts/gen_voice_suite.py
  scripts/parity/generate.py
  scripts/eval_heldout/generate.py
  scripts/gen_api_routes.py
)

if [[ -n "${EXPORT_WEB_CONTRACT_BIN:-}" ]]; then
  echo "== ${EXPORT_WEB_CONTRACT_BIN}"
  CARGO_MANIFEST_DIR="${PWD}" "${EXPORT_WEB_CONTRACT_BIN}" >/dev/null
else
  echo "== cargo run --no-default-features --bin export_web_contract"
  cargo run --locked --no-default-features --bin export_web_contract >/dev/null
fi

state() {
  git status --porcelain
  git diff
}

before="$(state)"
if [[ -n "${CI:-}" && -n "$before" ]]; then
  echo "the tree is not clean before the generators run:" >&2
  git status --porcelain >&2
  exit 1
fi

for generator in "${generators[@]}"; do
  echo "== ${generator}"
  python3 "${generator}" >/dev/null
done
echo "== cargo fmt --all"
cargo fmt --all

if [[ "$(state)" != "$before" ]]; then
  git status --porcelain
  git --no-pager diff --stat
  {
    echo "generated files are stale. Run and commit:"
    printf '  python3 %s\n' "${generators[@]}"
    echo "  cargo fmt --all"
  } >&2
  exit 1
fi
echo "generators are a no-op"
