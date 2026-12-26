# `HookChain`: several hooks in one run (ROADMAP S3)

`Driver::set_hook` takes one [`Hook`]. A host that wants a path policy, a command policy and its own wrap-up installs a
[`HookChain`], which is itself a `Hook` and runs its members in the order they were added with `with`.

| Call-out | What the chain does |
|---|---|
| `before_model` | Asks members in order; the first `Stop` is returned and later members are not asked. `Continue` if none stops. |
| `before_tool` | Asks members in order. The first `Deny` is returned and later members are not asked. A `Patch` replaces the arguments the *next* member sees; the last patch is returned. `Allow` if no member patched or denied. |
| `after_tool` | Asks members in order. A rewrite replaces the outcome the *next* member sees; the last rewrite is returned. `None` if no member rewrote. |
| `on_stop` | Tells every member, in order. No member can stop the others being told. |

An empty chain does nothing, like no hook. A deny after a patch denies: the patch is dropped with the call.

Tests: `cargo test --locked --all-features --test hookchain` (names state each rule above).
