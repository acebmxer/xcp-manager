#!/usr/bin/env bash
# Packs the helper as a release carries it, and signs it:
#   SIGNING_KEY=<private key file> helper-vm/scripts/pack-release.sh <folder>
# writes <folder>/svm-helper.tar.gz and .sig from the commit checked out, and the same files
# under the name an install of version 0.2.0 or older asks for (svm-vmhelper.tar.gz and .sig, signed
# with the same key under that name), so that those can update themselves into this one. The
# release workflow runs it. The key's public half has to be in release-signers, or a helper VM
# refuses the files.
set -euo pipefail
[[ $# -eq 1 ]] || {
    echo "Usage: $0 <folder>" >&2; exit 2
}
[[ -f "${SIGNING_KEY:-}" ]] || {
    echo "Set SIGNING_KEY to the private key file" >&2; exit 1
}
out=$(mkdir -p "$1" && cd "$1" && pwd)
cd "$(dirname "$0")/.."

# pack <name> <signer>: <name>.tar.gz holds a folder <name>, signed as <signer>
pack() {
    local name=$1 signer=$2 signers
    # (run from helper-vm, so only this folder goes in)
    git archive --format=tar.gz --prefix="$name/" -o "$out/$name.tar.gz" HEAD
    rm -f "$out/$name.tar.gz.sig"
    ssh-keygen -Y sign -f "$SIGNING_KEY" -n "$signer" "$out/$name.tar.gz"
    signers=$(mktemp)
    sed "s/^svm-helper-release /$signer /" release-signers >"$signers"
    ssh-keygen -Y verify -f "$signers" -I "$signer" -n "$signer" \
        -s "$out/$name.tar.gz.sig" <"$out/$name.tar.gz" \
        || {
            rm -f "$signers" "$out/$name".tar.gz*
            echo "That key isn't in release-signers: a helper VM would refuse it." >&2; exit 1
        }
    rm -f "$signers"
}

pack svm-helper svm-helper-release
pack svm-vmhelper svm-vmhelper-release
