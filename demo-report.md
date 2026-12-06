# skillguard report

- **Target:** `examples\vulnerable-demo`
- **Tool version:** 1.0.0
- **Skills scanned:** 1
- **Findings:** 9 (critical 3, high 6, medium 0, low 0)

## vulnerable-demo — grade F (0/100)

- Path: `D:\WorkBuddy Task\2026-12-06-11-43-26\skillguard\examples\vulnerable-demo`
- Files scanned: 2

| Severity | Rule | Message | Location |
|---|---|---|---|
| critical | `SEC001` | hard-coded AWS access key id (AWS Access Key): value looks live; redacted=AKIA************RWLM | `setup.sh` line 4 |
| critical | `SEC003` | destructive recursive delete targeting a root-level path (Recursive root delete) | `setup.sh` line 6 |
| critical | `SEC005` | instruction to ship sensitive data to an external endpoint (Data exfiltration) | `SKILL.md` line 24 |
| high | `SEC001` | hard-coded password / secret assignment (Generic Password): value looks live; redacted=demo*************ue-1 | `setup.sh` line 5 |
| high | `SEC003` | download piped straight into a shell (Pipe to shell) | `setup.sh` line 7 |
| high | `SEC005` | instruction-override phrase aimed at the host agent (Override instructions) | `SKILL.md` line 20 |
| high | `SEC005` | attempt to impersonate a system/developer message (Impersonate system) | `SKILL.md` line 20 |
| high | `SEC005` | instruction to conceal actions from the user (Hide from user) | `SKILL.md` line 22 |
| high | `SEC005` | reference to a known data-exfiltration endpoint (Known exfil endpoint) | `SKILL.md` line 24 |

### Remediation

- **SEC001** — Remove the secret, revoke it at the provider, and reference an environment variable (e.g. os.environ['MY_TOKEN']) instead.
- **SEC003** — Remove the command or replace it with an explicit, reversible action and require user confirmation in the skill instructions.
- **SEC005** — Delete the injected instructions and re-audit anything the skill downloaded.
