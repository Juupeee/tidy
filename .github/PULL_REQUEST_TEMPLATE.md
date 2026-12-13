<!--
  Keep this short. The reviewer reads the diff, not the essay.
-->

## What changed

<!-- One or two sentences. If it fixes an issue, link it: Fixes #123 -->

## Why

<!-- The problem this solves. If behaviour changes, say what it was before. -->

## How it was tested

<!--
  Paste the `cargo test` summary. For anything touching delete, shred, scans or
  the allowlists, say which test would fail without this patch.
-->

```
$ cargo test
```

## AI assistance

<!-- Required. "None" is a fine answer. -->

- AI-assisted: <!-- none / tool name + what it wrote / pair-programmed -->

## Checklist

- [ ] `cargo fmt --all` and `cargo clippy --all-targets -- -D warnings` pass
- [ ] `cargo test` passes
- [ ] New behaviour has a test that fails without this change
- [ ] Destructive paths still go through `util::safe_target` and keep their confirmation step
- [ ] No new runtime dependency, or the reason is explained above
- [ ] Release binary is still under 3 MB
- [ ] No real paths, usernames or personal data in the diff, tests or screenshots

## Screenshots

<!-- For UI changes only. Use a demo folder, not your own drive. -->
