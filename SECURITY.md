# Security policy

## Supported versions

| Version | Supported |
| --- | --- |
| Latest release | :white_check_mark: |
| Older releases | :x: |

Fixes go into the next release rather than being backported.

Nothing has been released yet.

## Reporting a vulnerability

Report privately through GitHub, not in a public issue:

1. Open the [Security tab](https://github.com/acebmxer/xcp-manager/security) of
   this repository.
2. Choose **Report a vulnerability**.
3. Describe the issue, how to reproduce it, and what an attacker gains.

Expect an acknowledgement within a few days. Please give a reasonable window
for a fix before disclosing publicly.

## Scope

In scope: the app, the Helper VM in `helper-vm/`, their release files and this
repository's workflows.

Out of scope: a pool account doing what XCP-ng already allows it to do. Also out of scope: problems in XCP-ng
itself (report those to its project), and anything requiring an attacker to
already have root on the host.
