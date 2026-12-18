kind: feat: `AntSpawnSession::exec_in` runs a command in a chosen directory
---
`exec_in(cmd, Some(cwd))` sends a `cwd` with the exec request; `exec` is unchanged and still runs in the workspace root. AntSpawn takes `cwd` relative to the session workspace only, so an absolute path, a drive letter or `..` is refused and the refusal is returned as an error; this client does not check the path itself. Tested against a fake that records what is sent and returns an error reply; the fake does not apply AntSpawn's path rule, and no real session was run.
