## Source Map

```text
stask/
|-- Cargo.toml          # depends on the shared template-stask runner
|-- README.md           # generated from branch guidance plus local overlays
|-- AGENTS.md           # generated maintainer guidance
`-- src/
    |-- lib.rs          # local registry composition
    |-- main.rs         # thin call to stask::run()
    `-- extensions.rs   # repository-specific just-x registry
```
