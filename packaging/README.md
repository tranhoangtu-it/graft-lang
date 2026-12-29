# Package managers

The files here are prepared but not published. Each needs the version and the checksums of a
release, which `fill.py` puts in. Take `SHA256SUMS` from the page of the release, then run

```console
$ python packaging/fill.py 1.0.0 SHA256SUMS filled
```

and use what is in `filled`. All of them download the archives that
[`release.yml`](../.github/workflows/release.yml) attaches to a release. None of the names has been
checked against the public registries, so look there first.

## winget

The three files in `filled/winget` are one manifest. Check it with
`winget validate --manifest filled/winget` and try it with `winget install --manifest
filled/winget`, which needs `winget settings --enable LocalManifestFiles` in an administrator
window once. To publish, fork <https://github.com/microsoft/winget-pkgs>, put the files under
`manifests/t/TranHoangTu/Graft/<version>/` and open a pull request. Microsoft asks the author of a
first pull request to sign its contributor agreement.

## Scoop

Make a repository named `scoop-graft` under your account and put `filled/scoop/graft.json` in its
folder `bucket`. Users then run

```console
$ scoop bucket add graft https://github.com/tranhoangtu-it/scoop-graft
$ scoop install graft
```

## Homebrew

The formula is for Homebrew on Linux, since there is no build for macOS. Make a repository named
`homebrew-graft` and put `filled/homebrew/graft-lang.rb` in its folder `Formula`. Users then run
`brew install tranhoangtu-it/graft/graft-lang`.

## npm

You need an account on npmjs.com. In `filled/npm`, run `npm pack --dry-run` to see what goes in,
and `npm publish` to publish it. Publish only after the release of the same version is public,
because installing the package downloads from it.
