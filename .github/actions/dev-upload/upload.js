'use strict';

// A separate debug-signed development build, never the user's Preview signing key.
const fs = require('node:fs');
const path = require('node:path');
const deps = path.join(process.env.GITHUB_WORKSPACE, '.github', 'actions', 'preview-upload', 'node_modules', '@actions');
const core = require(path.join(deps, 'core'));
const { DefaultArtifactClient } = require(path.join(deps, 'artifact'));

async function main() {
  const root = path.join(process.env.RUNNER_TEMP, 'sunrise-091', 'target', 'android');
  const matches = fs.readdirSync(root).filter((name) =>
    name === 'starling-dev-0.9.1-arm64-v8a.apk');
  if (matches.length !== 1) throw new Error(`Expected the 0.9.1 dev APK, found ${matches.length}`);
  const result = await new DefaultArtifactClient().uploadArtifact(
    'starling-091-renderer-dev-arm64-v8a',
    [path.join(root, matches[0])],
    root,
    { retentionDays: 30, compressionLevel: 0 },
  );
  core.info(`Uploaded experimental development APK (artifact ${result.id})`);
}

main().catch((error) => core.setFailed(error.message));
