#!/usr/bin/env bash
# Read-only admission and final check for a manual CI dispatch on a patch branch.
set -euo pipefail

ref_pattern='^refs/heads/patch/[0-9]+\.[0-9]+\.[0-9]+$'
if [[ ! ${GITHUB_REF:-} =~ $ref_pattern ]]; then
    echo '::error::Patch preflight requires a patch/X.Y.Z branch.'
    exit 1
fi
if [[ ! ${PATCH_SHA:-} =~ ^[0-9a-f]{40}$ ]]; then
    echo '::error::Set candidate to the full commit SHA of the merged patch.'
    exit 1
fi
if [[ ${GITHUB_SHA:-} != "$PATCH_SHA" ]]; then
    echo '::error::The dispatch SHA does not match the requested candidate.'
    exit 1
fi
if ! checkout=$(git rev-parse --verify 'HEAD^{commit}') || [[ $checkout != "$PATCH_SHA" ]]; then
    echo '::error::The checkout does not match the requested patch candidate.'
    exit 1
fi
if ! tip=$(timeout -k 2s 15s git ls-remote --exit-code "$GITHUB_SERVER_URL/$GITHUB_REPOSITORY.git" "$GITHUB_REF"); then
    echo '::error::Could not read the live patch tip.'
    exit 1
fi
if [[ $tip != "$PATCH_SHA"$'\t'"$GITHUB_REF" ]]; then
    echo '::error::The patch branch moved; this run is not a preflight for its current tip.'
    exit 1
fi
printf 'Verified %s at %s\n' "${GITHUB_REF#refs/heads/}" "$PATCH_SHA"
