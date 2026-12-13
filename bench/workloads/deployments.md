# Benchmark images

The [workload registry](registry.mjs) selects the apps for each group.
The [remote runner](../REMOTE.md) runs the group's own recipe. An image tag
or a version file alone does not establish that an app passed its checks.

## Build-toolchain evidence in native images

The ASP.NET Native AOT image contains `/app/dotnet-sdk-version.txt`, the
output of `dotnet --version` in the same build stage and directory as
`dotnet publish`. The finished image has no SDK or .NET CLI. The version
file names the build SDK, not an installed runtime or the native linker.

The Catalog and Live Phoenix images retain `/app/releases/OTP_VERSION`
from the Erlang installation used to build the release. That is the
builder's OTP patch version; the running release can independently report
Elixir, OTP major and ERTS. Neither ERTS alone nor an unrelated image with
the same BEAM executable establishes the OTP patch.

The image builds compare the shipped file against the builder's file. The hosted Phoenix
Catalog parity check also runs the standalone image-bound probe and requires the build
patch in its report.

New [Catalog group attempts](../catalog/README.md) retain normalized image runtime
observations after timing. These observations do not prove what the serving
process resolved.

For a local check, use the full image ID from the exact build
(`docker build --iidfile`), not its tag. Read the appropriate file without
starting the app or pulling an image:

```sh
docker run --rm --pull=never --network=none --read-only --no-healthcheck \
  --entrypoint /bin/cat "$image_id" "$version_file"
```

A missing file on an older image is unknown, not a reason to use the
current recipe's version. The image-side files are inputs for future builds.
The Catalog runtime probe can read the OTP file, but the AOT SDK file is
not yet collected into a round receipt. Neither changes past results or
qualifies a new round.
