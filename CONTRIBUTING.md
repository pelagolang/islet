# Contributing

- Branches: `<author>/<type>/<short-name>`, for example `claude/feat/store-layout`.
- Commit subjects and PR titles: Conventional Commits, `type(scope): imperative summary`. Types: `feat`, `fix`, `perf`,
  `refactor`, `docs`, `test`, `chore`, `ci`, `build`, `revert`. The summary starts lowercase and has no trailing period.
  Use `!` or a `BREAKING CHANGE:` footer for breaking changes. CI lints both.
- Pull requests use the template; tick every box (mark N/A ones as N/A).
- Comments and docs must not refer to internal planning material (task or card ids, boards, plan documents, private files). Say what the code does and why; link a public issue or PR (`#123`) if a pointer helps.

## CI on pull requests

A pull request runs the fast Linux set (schema checks, `rust` on Linux, brand on Linux, title and commit lint).
Windows and macOS run on every push to `main`, and on a pull request that carries the **`full-ci`** label
(sidebar, Labels, `full-ci`; or `gh pr edit <n> --add-label full-ci`). Use it for changes to paths, files, processes or anything platform specific.
A new push cancels the older run of the same PR; runs on `main` are never cancelled.

macOS is off by default (the hosted macOS queue is slow). Run it by hand (Actions, Run workflow) or label a PR `macos-ci`.
