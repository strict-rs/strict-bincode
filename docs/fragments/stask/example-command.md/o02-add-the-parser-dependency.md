## Add the parser dependency

Declare `bpaf`, `template-core` and `thiserror` in the root `Cargo.toml`, because this workspace does not otherwise depend on them directly.

```toml
[workspace.dependencies]
bpaf = { version = "0.10.0", default-features = false, git = "https://github.com/strict-rs/strict-bpaf.git", branch = "strict" }
template-core = { version = "0.6.1", git = "https://github.com/earthlings-dev/template-rs.git", branch = "main" }
thiserror = { version = "2.1.0", git = "https://github.com/strict-rs/strict-thiserror.git", branch = "strict" }
```

Add them to the `stask` dependencies for the parser, the command output and the typed registration errors.

```toml
[dependencies]
bpaf.workspace = true
template-core.workspace = true
template-stask.workspace = true
thiserror.workspace = true
```
