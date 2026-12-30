#!/usr/bin/env bash
# Packs the helper as a release carries it, and signs it:
#   SIGNING_KEY=<private key file> helper-vm/scripts/pack-release.sh <folder>
# writes <folder>/svm-vmhelper.tar.gz and .sig from the commit checked out. The
# release workflow runs it. The key's public half has to be in release-signers,
# or a helper VM refuses the files.
set -euo pipefail
[[ $# -eq 1 ]] || { echo "Usage: $0 <folder>" >&2; exit 2; }
[[ -f "${SIGNING_KEY:-}" ]] || { echo "Set SIGNING_KEY to the private key file" >&2; exit 1; }
out=$(mkdir -p "$1" && cd "$1" && pwd)
cd "$(dirname "$0")/.."
# (run from helper-vm, so only this folder goes in)
git archive --format=tar.gz --prefix=svm-vmhelper/ -o "$out/svm-vmhelper.tar.gz" HEAD
rm -f "$out/svm-vmhelper.tar.gz.sig"
ssh-keygen -Y sign -f "$SIGNING_KEY" -n svm-vmhelper-release "$out/svm-vmhelper.tar.gz"
ssh-keygen -Y verify -f release-signers -I svm-vmhelper-release -n svm-vmhelper-release \
  -s "$out/svm-vmhelper.tar.gz.sig" <"$out/svm-vmhelper.tar.gz" ||
  { rm -f "$out"/svm-vmhelper.tar.gz*; echo "That key isn't in release-signers: a helper VM would refuse it." >&2; exit 1; }
