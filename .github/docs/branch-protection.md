# Branch Protection

This repository keeps the intended GitHub ruleset in `.github/rulesets/protected-branches.json`.

Apply it from an account with repository admin permissions:

```bash
gh api \
  --method POST \
  -H "Accept: application/vnd.github+json" \
  /repos/gpilikin/TestLens/rulesets \
  --input .github/rulesets/protected-branches.json
```

The ruleset protects `main`, `master`, and `dev` by requiring pull requests,
blocking branch deletion and force pushes, requiring linear history, and requiring
the Ubuntu and macOS CI checks to pass before merge.
