# Problems found in the original helper, and what this one does

Found by reading helper 2.5.0 of Simple VM Manager (commit 84d51ef), not by running it.

## Security

| # | In the original | Here |
|---|---|---|
| 1 | The root password and the Claude token or API key were plain text in `/etc/svm-helper/secrets.json`. | Encrypted with `systemd-creds`, tied to the TPM when the VM has one. Without a TPM the key is on the VM's own disk, and setup says so. |
| 2 | Setup and updates ran code from GitHub as root with no signature check; the install used the moving `main` branch. | Releases are signed, and checked before anything in them is unpacked. |
| 3 | An update could go back to an older version. | An older version is refused. |
| 4 | ESXi and vCenter certificates were not checked when the password was sent, and an unknown Proxmox SSH key was accepted the first time. | Each server has to be approved on the VM (`sudo svm-vmhelper approve`). Its certificate or SSH key is checked on every copy. |
| 5 | The phone sign-in page for Claude was plain HTTP on every network address. | There is no page. Setup shows Claude's own link, and the code is pasted into the terminal. |
| 6 | Claude Code was installed by piping a download into a shell. | The download is checked against Anthropic's signed list of checksums before it is run. |
| 7 | Python packages had no checksums, and their dependencies were not pinned. | Every package is pinned with its checksum. |
| 8 | Alert tokens were also plain text in `state.json`. | Encrypted. |
| 15 | A conversion source that redirected could receive the source's password at another address. | Redirects are not followed. |
| 16 | Setup trusted the other servers' certificates without showing them. | It shows them and asks. |

## Reliability

| # | In the original | Here |
|---|---|---|
| 9 | A failed alert was never retried. | It is tried again, less often each time, for 24 hours. |
| 10 | Quiet hours dropped non-critical alerts for good. | They are held and sent when quiet hours end. |
| 11 | An alert with the same time as the last one handled was skipped. | Alerts are told apart by their id. |
| 12 | Saving the pool's settings removed the old value before adding the new one, so a failure in between lost them. | The value is replaced in one step. |
| 17 | More than 10 new alerts in one minute: the rest were never sent. | They wait their turn and are sent. |
| 18 | After a certificate change, disk copies stayed stopped. | They are tried again. |

## Also worth knowing

| # | | |
|---|---|---|
| 13 | With Claude on, data about the pool goes to Anthropic. | The README says what is sent. |
| 14 | The original's header still mentioned NAS backups, which had been removed. | The mention is gone. |
