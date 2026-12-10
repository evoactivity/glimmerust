# Upstream tests

These are the tests of `@glimmer/syntax`, copied without changes from
`packages/@glimmer/syntax/test` in the
[ember.js repository](https://github.com/emberjs/ember.js), at commit
`3389069521`. The tests last changed in commit `cf9841b3a0`.

They run in Node with QUnit, with `pnpm test:upstream`. The test files import
`@glimmer/syntax`, which `test/harness/register.js` sends to `js/index.js`.
They also import a few helpers from other packages in the ember.js repository,
and `test/harness` has copies of those.

Do not edit these files. To update them, copy the folder again from a newer
commit, and change the commit in this file.
