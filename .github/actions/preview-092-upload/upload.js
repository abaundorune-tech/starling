'use strict';

const fs = require('node:fs');
const path = require('node:path');
const deps = path.join(process.env.GITHUB_WORKSPACE, '.github', 'actions', 'preview-upload', 'node_modules', '@actions');
const core = require(path.join(deps, 'core'));
const { DefaultArtifactClient } = require(path.join(deps, 'artifact'));

async function main() {
  const root = path.join(process.env.RUNNER_TEMP, 'sunrise-092', 'target', 'android');
  const name = 'starling-preview-0.9.2-arm64-v8a.apk';
  if (!fs.statSync(path.join(root, name)).isFile()) throw new Error('Preview APK missing');
  const result = await new DefaultArtifactClient().uploadArtifact(
    'starling-092-preview-upgrade-arm64-v8a', [path.join(root, name)], root,
    { retentionDays: 90, compressionLevel: 0 },
  );
  core.info(`Uploaded preview upgrade (artifact ${result.id})`);
}

main().catch((error) => core.setFailed(error.message));
