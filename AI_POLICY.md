# AI policy

AI writes a lot of code now, including some of the code in this repository. The
rule here is not "no AI". It is "no anonymous AI": whoever opens a pull request
is responsible for every line in it, and the project says out loud where AI is
involved.

## If you use AI to write a contribution

Say so in the pull request, in the AI field of the template. One line is enough:

```
AI-assisted: yes, Claude Code for the scanner; I wrote and checked the test myself.
```

Then confirm the three things that actually matter:

1. **You read the whole diff.** Not the summary of it — the diff.
2. **You can explain why each change is there**, and what happens if it is wrong.
3. **You ran it.** `cargo test` and, for anything that deletes, a real run against
   a throwaway folder.

Undisclosed AI contributions are closed when they are found, not because the tool
was used but because the author cannot answer questions about their own patch.

## What gets rejected regardless of how it was written

- Pull requests that invent facts: made-up benchmarks, fake macOS behaviour,
  invented API names, or claims about filesystem semantics nobody verified.
- Bulk "modernisation" PRs that touch files the change has nothing to do with.
- A generated rewrite of a module with no test showing it behaves the same.
- Comments and commit messages that describe intention rather than what the code
  does, which is the most common AI tell and the least useful.
- Anything that weakens a safety check to make a test pass.

## Where AI is used on the project side

Being symmetric about it:

- **Review.** Every pull request gets an automated first review from
  [CodeRabbit](https://coderabbit.ai). Its comments carry a bot label; treat them
  as suggestions.
- **Maintenance.** The maintainer works with an AI assistant for triage, first-pass
  review and patch drafts. A person holds the repository, makes the merge
  decision, and is accountable for what ships.
- **Releases.** Built and packaged by script, with a manual click-through of the
  app before tagging.

If that arrangement changes — for example if an AI agent starts merging without a
person — this file gets updated first.

## Practical rules

- Do not paste other people's personal data into an AI tool and then into this
  repository. No real paths, usernames, hostnames or app inventories in
  screenshots, prompts, or tests.
- Security reports stay private. Do not feed them to a public model.
- If an AI tool produced a test that passes, check it fails without your change.
  Tests that pass either way are worse than no test.

## Why bother

A cleaner is a program that removes files. The failure mode is not an ugly UI,
it is somebody's only copy of something. Review time is the scarce resource that
keeps that from happening, and a pull request nobody can interrogate burns it.
Disclosure is cheap; unverified deletions are not.
