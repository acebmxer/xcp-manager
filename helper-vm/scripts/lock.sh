#!/usr/bin/env bash
# Writes requirements.txt and requirements-build.txt again: every Python package at its version
# and checksums. The packages named below keep the version they have in requirements.txt; what they
# depend on moves to the newest that fits. To move one, change its version there (Dependabot does),
# run this, run the tests, release.
# Needs podman (or set DOCKER=docker).
set -euo pipefail
cd "$(dirname "$0")/.."
pins=()
for name in xenapi anthropic cryptography; do
    pin=$(grep -oiE "^$name==[^ ;]+" requirements.txt) || {
        echo "No version of $name in requirements.txt" >&2; exit 1
    }
    pins+=("$pin")
done
out=$("${DOCKER:-podman}" run --rm -i --user 1000 -e HOME=/tmp docker.io/library/python:3.11-slim bash -s -- "${pins[@]}" <<'IN'
set -euo pipefail
cd /tmp
python -m venv v
v/bin/pip install -q uv >&2
printf '%s\n' "$@" >r.in
printf 'setuptools\nwheel\n' >b.in
v/bin/uv pip compile -q --universal --generate-hashes --python-version 3.11 --no-header r.in -o r.txt >&2
v/bin/uv pip compile -q --universal --generate-hashes --python-version 3.11 --no-header b.in -o b.txt >&2
echo ===R; cat r.txt; echo ===B; cat b.txt
IN
)
{
    echo "# Every package at its version and checksums, so setup.sh installs exactly these."
    echo "# Written by scripts/lock.sh."
    awk '/^===R/{f=1;next} /^===B/{f=0} f' <<<"$out"
} >requirements.txt
{
    echo "# What builds a package from source, installed first (also by scripts/lock.sh)."
    awk '/^===B/{f=1;next} f' <<<"$out"
} >requirements-build.txt
