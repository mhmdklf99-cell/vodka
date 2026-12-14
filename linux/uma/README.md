# VODKA-UMA test builds for Bazzite

This fork preserves the unmodified v0.7.0 baseline and two experimental Windows GNU builds. No performance improvement has been established. Test backups first. These builds require an x86-64-v3 host, umu-run, an existing compatible Proton, your own game directory and a matching native x64 d3dcompiler_47.dll in the prefix or next to vodka.exe. The launcher checks its SHA-256. No title, compiler DLL, SDK, external upscaler, prefix or private logs are included.

## Install a single variant

Extract the outer Actions ZIP if applicable. From the directory containing a tarball and its checksum, set variant to baseline, trace or combined. Use a fresh directory for each. The example defaults to trace.

```bash
variant=trace
sha256sum -c "VODKA-UMA-$variant.tar.gz.sha256" &&
mkdir "test-$variant" &&
tar -xzf "VODKA-UMA-$variant.tar.gz" -C "test-$variant" &&
cd "test-$variant/delivery" &&
sha256sum --check --quiet SHA256SUMS
```

Stop on any failed check. In the same shell run the following commands. Enter the path without shell quoting when prompted.

```bash
read -r -p 'Existing game folder or executable: ' game
"$variant/linux/uma/launch" --preview "$game"
"$variant/linux/uma/launch" "$game"
```

Preview checks prerequisites without starting the title. The launcher selects Series S and windowed 1280x720, caps at 30 and requests frame generation and external upscaling off. Verify observed output, external dispatch size (if observed) and generation in UMA_CONFIG with trace or combined. The title may use a different internal resolution. For a Steam shortcut use the launcher with --shortcut "$HOME/VODKA-Series-S.sh" before the game argument. Add that shell script as a non-Steam game with Steam compatibility disabled.

For trace or combined use the following command with a new output directory. It records until normal exit. Review the configuration and logs before comparing runs. Keep local paths private.

```bash
python3 "$variant/linux/uma/bench.py" "$HOME/uma-$variant-run1" --scheduler --start 60 --seconds 90 -- "$game"
```

Only combined accepts --opt workers, schedule, prep, fence or reuse. Repeat --opt for combinations. Pass --opt all for all five. Place switches before the game argument and after the collector's -- separator. All experiments default off. Use --gpu for extra timestamps. The optional --low writes a preset only if there is no different existing INI. Use separate data or back up saves and settings first. To roll back, close the test build and return to the original launcher. Keep saves, undo any preset added deliberately and remove the test shortcut.

The GNU build differs from the MSVC release in its guard and linker options. Three Windows GPU crate checks failed under Wine on both stock and combined, including a guarded-memory assertion and two runtime HLSL compilation checks. Gameplay and GPU correctness remain unverified.

## Reproduce the builds

Use the full Git history from https://github.com/mhmdklf99-cell/vodka/tree/uma-v070. Each variant uses the final launch and build scripts, with runtime code pinned to these revisions.

| Variant | Runtime commit |
| --- | --- |
| baseline | ad61e45734ef790fe2de3f16e425eb566e48fc2d |
| trace | 22ee5aec4f2b4f6b6558f1cf85daafd176873ef3 |
| combined | 07c97f519839d7e8c9abb5e29fb8c5d7f21cc1ab |

Run from the repository root with Git and rootless Podman. The example builds trace. Change the two variables together for another variant. The same packaging script is used for recovered builds and CI. PE timestamps and checksums can change on rebuild.

```bash
set -e
variant=trace
revision=22ee5aec4f2b4f6b6558f1cf85daafd176873ef3
job=$(mktemp -d)
mkdir "$job/src"
git archive "$revision" | tar -x -C "$job/src"
git archive HEAD linux scripts/uma-delivery | tar -x -C "$job"
podman build -t localhost/uma-builder -f linux/uma/Containerfile linux/uma
podman run --rm -v "$job:/job:Z" localhost/uma-builder bash -ec '
  bash linux/uma/build-gnu /job/src /job/portable "$1"
  bash scripts/uma-delivery/package "$1" /job/portable /job/out
' bash "$variant"
ls -l "$job/out"
```

Run linux/uma/check in a full uma-v070 checkout with the toolchain in the Containerfile. Export the original nine source and tooling commits individually using the following command.

```bash
git format-patch -o patches ad61e45734ef790fe2de3f16e425eb566e48fc2d..b2e07a76ee1edb301de658491d7ecffc174a720d
```
