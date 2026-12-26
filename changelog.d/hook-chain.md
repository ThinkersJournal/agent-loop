kind: feature: HookChain runs several hooks in order
---
`HookChain` is a `Hook` that holds several hooks and is installed with `Driver::set_hook`. The first `Deny` or `Stop` wins and later hooks are not asked. A patch or a rewrite is what the next hook sees. Every hook is told of a stop. See `docs/HOOKCHAIN.md`.

The root `Cargo.lock` takes proc-macro2 1.0.109 (one package, no `Cargo.toml` change).
