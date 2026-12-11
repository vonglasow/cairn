#!/bin/sh
# Makes a version on main: refuses what is not one, checks, tags here; `next` only says it.
set -eu

refuse() {
	echo "release: $1" >&2
	exit 1
}

command -v git-cliff >/dev/null || refuse "git-cliff is missing. Install it: brew install git-cliff."

last=$(git describe --tags --abbrev=0 --match 'v[0-9]*')
version=$(git cliff --config cliff.toml --bumped-version 2>/dev/null)
case $version in
v[0-9]*.[0-9]*.[0-9]*) ;;
*) refuse "\"$version\" is no version." ;;
esac
[ "$version" != "$last" ] || refuse "nothing to release since $last."
! git rev-parse -q --verify "refs/tags/$version" >/dev/null || refuse "the tag $version is there already."

if [ "${1:-}" = next ]; then
	echo "$version"
	exit 0
fi
[ "$(git branch --show-current)" = main ] || refuse "run it on main."
[ -z "$(git status --porcelain)" ] || refuse "the tree has changes. Commit or stash them first."

prek run --all-files
git cliff --config cliff.toml --unreleased --tag "$version" 2>/dev/null
git tag -a "$version" -m "$version"
echo "Tagged $version. Push it: git push origin $version"
