## Workspace Setup

The root `justfile` dispatches standard workflows to the installed `template` executable. `just x` compiles the consumer runner against `template-stask`. Add `template-core` to the runner when a local command uses its APIs.

Run `just init` once to install developer tools and the `template precommit` hook launcher.
